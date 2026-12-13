//! The `opencode` host's tasks handed back to the process that runs `craft review run --delegate`
//! (realm @nick/craft, nodes #496, #626, #627): the OpenCode plugin runs each, on 1.x and 2.x, as a child
//! session of the calling session, which `opencode run` cannot make. A task goes out as a `task`
//! event on the event stream, its key fresh per dispatch and its working directory the repository
//! the run reviews; its reply comes back on stdin as one JSON line, `{"key":n,"text":…}` or
//! `{"key":n,"error":…}` (`delegate_read.rs`), a text with the host's identity and spend beside it
//! when the plugin read them (`delegate_spend.rs`). The text is read as an `opencode run` reply is
//! ([`answer_of`]); an error as the agent's failed turn, whose words are read for a usage limit as
//! a failed exit's are, so it stops the run as there. A dispatch dropped before its reply — past
//! its deadline, or its round stopped — is said with a `task_cancelled` event, for the plugin to
//! stop that child. A dispatch whose event the stream's queue did not take, or whose event it took
//! and the breaking stream never wrote ([`Delegate::lost`]; realm @nick/craft, node #729), or made
//! once the input closed, stops the run, resumable: no later task could answer either.

use std::collections::{HashMap, HashSet};
use std::io::BufRead;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use craft_agent::pi::answer::answer_of;
use craft_agent::{AgentBackend, AgentError, AgentReply, AgentRequest, Identity, Spent, Usage};
use serde_json::Value;
use tokio::sync::oneshot;

use super::events::{Event, Sink};
use super::task::Task;

#[path = "delegate_read.rs"]
mod read;
#[path = "delegate_spend.rs"]
mod spend;

/// A task's text, with what the host said of who answered and what it spent.
#[derive(Debug)]
struct Heard {
    text: String,
    identity: Option<Identity>,
    usage: Option<Usage>,
    cost_usd: Option<f64>,
}

/// A reply: what was heard, or the failure's words.
type Said = Result<Heard, String>;
type Pending = HashMap<u64, oneshot::Sender<Said>>;

struct Shared {
    next: AtomicU64,
    pending: Mutex<Pending>,
    /// Set once the input closed: no reply can come any more.
    closed: AtomicBool,
    /// The dispatches whose event the stream's queue took and never wrote.
    lost: Mutex<HashSet<u64>>,
    /// Each task's label by its id, for the event.
    labels: Mutex<HashMap<String, String>>,
    /// Offers an event to the event stream; whether its queue took it.
    emit: Box<dyn Fn(Event) -> bool + Send + Sync>,
    log: Box<dyn Fn(&str) + Send + Sync>,
}

/// The backend that hands each task to the delegating process.
#[derive(Clone)]
pub(crate) struct Delegate(Arc<Shared>);

impl std::fmt::Debug for Delegate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Delegate")
    }
}

/// Why a dispatch has no reply: the delegating process's input ended, or could not be read.
const CLOSED: &str = "its input to craft ended";
/// Why a dispatch failed before any reply could come: its event was not queued.
const UNSENT: &str = "a task could not be handed to it";
/// Why a dispatch failed before any reply could come: its event was queued, and the event stream
/// broke before it was written.
const UNWRITTEN: &str = "a task's event was lost as the event stream to it broke";

/// The run stops on either: no later task could answer (`AgentError::HostGone`, outcome.rs).
fn gone(why: &str) -> AgentError {
    AgentError::HostGone(why.to_owned())
}

impl Delegate {
    /// A delegate whose events go to `emit`, which says whether the stream's queue took it, and
    /// whose passed-over reply lines are said to `log`; replies come through
    /// [`Delegate::deliver`].
    pub(crate) fn new(
        emit: impl Fn(Event) -> bool + Send + Sync + 'static,
        log: impl Fn(&str) + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(Shared {
            next: AtomicU64::new(1),
            pending: Mutex::new(HashMap::new()),
            closed: AtomicBool::new(false),
            lost: Mutex::new(HashSet::new()),
            labels: Mutex::new(HashMap::new()),
            emit: Box::new(emit),
            log: Box::new(log),
        }))
    }

    /// A delegate whose replies are read from the input `input` opens on a thread of their own;
    /// once the input ends, every dispatch still waiting fails, and every later one at once.
    pub(crate) fn reading<I: BufRead + 'static>(
        input: impl FnOnce() -> I + Send + 'static,
        emit: impl Fn(Event) -> bool + Send + Sync + 'static,
        log: impl Fn(&str) + Send + Sync + 'static,
    ) -> Self {
        let delegate = Self::new(emit, log);
        let reader = delegate.clone();
        std::thread::spawn(move || reader.read_replies(input()));
        delegate
    }

    /// A delegate wired to `sink` as `review run --delegate` wires it: its events and its
    /// passed-over reply lines offered to the sink's stream, told of each event the stream's queue
    /// took and never wrote ([`Delegate::lost`]; realm @nick/craft, node #729), its replies read
    /// from the input `input` opens ([`Delegate::reading`]).
    pub(crate) fn wired<I: BufRead + 'static>(
        sink: &Sink,
        input: impl FnOnce() -> I + Send + 'static,
    ) -> Self {
        let (events, lines) = (sink.clone(), sink.clone());
        let delegate = Self::reading(input, move |e| events.emitted(e), move |l| lines.log(l));
        sink.on_lost(delegate.hearing_losses());
        delegate
    }

    /// Names the round's tasks, so each `task` event carries its label.
    pub(crate) fn name(&self, tasks: &[Task]) {
        let mut labels = self.0.labels.lock().unwrap_or_else(PoisonError::into_inner);
        for t in tasks {
            labels.insert(t.id.clone(), t.label.clone());
        }
    }

    /// What hears the events the stream's queue took and never wrote ([`super::events::Sink::on_lost`])
    /// for this delegate ([`Delegate::lost`]), holding it weakly: the sink it is given to is the one
    /// this delegate's own events go to, which the delegate holds, so the sink must not hold the
    /// delegate back — no cycle keeps either alive.
    fn hearing_losses(&self) -> impl Fn(&Event) + Send + Sync + 'static {
        let shared = Arc::downgrade(&self.0);
        move |event| {
            if let Some(shared) = shared.upgrade() {
                Self(shared).lost(event);
            }
        }
    }

    /// `event`, which the stream's queue took and never wrote ([`super::events::Sink::on_lost`]):
    /// the dispatch whose task it was fails at once, as one whose event was not queued — no reply
    /// can come to a task never handed out.
    fn lost(&self, event: &Event) {
        if let Event::Task { key, .. } = event {
            self.0
                .lost
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(*key);
            self.pending().remove(key);
        }
    }

    /// Every dispatch still waiting fails, and every later one at once: no reply can come any more.
    fn close(&self) {
        self.0.closed.store(true, Ordering::SeqCst);
        self.pending().clear();
    }

    fn pending(&self) -> MutexGuard<'_, Pending> {
        self.0
            .pending
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn label_of(&self, id: &str) -> String {
        let labels = self.0.labels.lock().unwrap_or_else(PoisonError::into_inner);
        labels.get(id).cloned().unwrap_or_else(|| id.to_owned())
    }
}

/// A dispatch still waiting when its future is dropped: the delegating process is told to stop it.
struct Waiting<'a> {
    delegate: &'a Delegate,
    key: u64,
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        if self.delegate.pending().remove(&self.key).is_some() {
            (self.delegate.0.emit)(Event::TaskCancelled { key: self.key });
        }
    }
}

/// The reply as the round reads an agent's: an answer, no answer, or a failure's words.
fn reply_of(said: Said) -> Result<AgentReply, AgentError> {
    let Heard {
        text,
        identity,
        usage,
        cost_usd,
    } = said.map_err(|subtype| AgentError::Failed { subtype })?;
    let Some(answer) = answer_of(&text) else {
        return Err(AgentError::NoAnswer {
            stderr: String::new(),
            stdout: text.trim().to_owned(),
            spent: Spent { usage, cost_usd },
        });
    };
    Ok(AgentReply {
        structured: Some(Value::Object(answer)),
        text: Some(text),
        usage,
        cost_usd,
        denials: Vec::new(),
        identity,
    })
}

impl AgentBackend for Delegate {
    async fn run(&self, request: &AgentRequest) -> Result<AgentReply, AgentError> {
        let key = self.0.next.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.pending().insert(key, tx);
        // Checked after the insert: a close between the two has cleared it, or is seen here.
        if self.0.closed.load(Ordering::SeqCst) {
            self.pending().remove(&key);
            return Err(gone(CLOSED));
        }
        let waiting = Waiting {
            delegate: self,
            key,
        };
        let sent = (self.0.emit)(Event::Task {
            key,
            id: request.label.clone(),
            label: self.label_of(&request.label),
            agent: request.agent.clone(),
            model: request.model.clone(),
            cwd: request.cwd.display().to_string(),
            prompt: request.prompt.clone(),
        });
        if !sent {
            self.pending().remove(&key);
            return Err(gone(UNSENT));
        }
        let said = rx.await;
        drop(waiting);
        said.map_err(|_closed| {
            let lost = self.0.lost.lock().unwrap_or_else(PoisonError::into_inner);
            gone(if lost.contains(&key) {
                UNWRITTEN
            } else {
                CLOSED
            })
        })
        .and_then(reply_of)
    }
}

#[cfg(test)]
#[path = "delegate_tests.rs"]
mod tests;
