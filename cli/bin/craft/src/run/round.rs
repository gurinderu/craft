//! One step's tasks (realm @nick/craft, node #453): each through the host's backend as its own
//! process, at most `concurrency` at once (`craft_agent::runner`), each until its kind's deadline;
//! then what the next submit tells the binary. A task past its deadline is abandoned, which the
//! binary fails at once; one that failed or gave no answer is left unanswered, for the binary to
//! hand out again. Once a task ran into the account's usage limit, or found the host not logged in,
//! no other is started: the limit goes to the submit (`--limit`), a missing login stops the run.
//! A task the provider refused for its request rate goes by the pace's rule (`craft_agent::pace`):
//! every refusal holds its model's lane; within the task's free asks in the round it is asked
//! again, no attempt spent — and at one task at a time, a refusal within free asks that is not one
//! already in flight when the model last slowed counts toward giving up; past them it only holds
//! the lane and fails as any task. Giving up stops the run as the usage limit does: a task refused
//! for itself never does; three or more of one model refused for everything in a round do, tasks
//! of different models counted apart; two of one model do only if the holds they waited reach ten
//! minutes (realm @nick/craft, node #889).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::num::NonZeroUsize;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use craft_agent::pace::Pace;
use craft_agent::runner::{Batch, run_paced};
use craft_agent::{AgentBackend, AgentError, AgentReply, AgentRequest, Spent};

use super::attempt::{Placed, Said};
use super::deadline::deadline_of;
use super::events::Event;
use super::host::Host;
use super::outcome::{Outcome, plan_outcome, refused_notes};
use super::prepare::{Prepared, prepare};
use super::round_ledger::RoundLedger;
use super::task::Task;
use super::watch::{Named, Refused, watch};

/// What a round runs with.
#[derive(Clone)]
pub(crate) struct RoundCtx<'a> {
    pub(crate) host: &'a Host,
    pub(crate) root: &'a Path,
    pub(crate) repo: &'a Path,
    pub(crate) concurrency: NonZeroUsize,
    /// Every task's deadline, in place of its kind's (tests).
    pub(crate) deadline: Option<Duration>,
    /// The pace's first backoff wait, in place of its own (tests; a debug build's integration
    /// tests set it by `CRAFT_PACE_BACKOFF_MS`, `paced::backoff_set`).
    pub(crate) backoff: Option<Duration>,
    /// Whether each model the tasks name is tried before its first task (`preflight.rs`).
    pub(crate) preflight: bool,
    pub(crate) log: &'a dyn Fn(&str),
    /// Where each event of the round goes (`--events json`).
    pub(crate) emit: &'a dyn Fn(Event),
    /// The exit status of a stopping signal once one arrived: the round's tasks are stopped then
    /// (realm @nick/craft, node #40).
    pub(crate) stop: tokio::sync::watch::Receiver<Option<u8>>,
}

/// What came of a round.
#[derive(Debug, Default)]
pub(crate) struct RoundResult {
    pub(crate) abandoned: Vec<String>,
    pub(crate) degraded: Vec<String>,
    pub(crate) limit: Option<String>,
    pub(crate) login: Option<String>,
    /// The tasks whose process was started, or that were tried and could not be.
    pub(crate) dispatched: u64,
    /// The last error line of each task that gave no answer.
    pub(crate) errors: Vec<String>,
    /// Why each task that answered it could not look could not: an answer, so never among
    /// `errors` (realm @nick/craft, nodes #511, #858).
    pub(crate) blocked: Vec<String>,
    /// What each task whose agent gave no answer last wrote, as `<task id>=<line>`, for the
    /// binary's stop on a round that died whole; a task whose agent wrote nothing is not in it.
    pub(crate) died: Vec<String>,
    /// The error each task that gave no answer met as its host reported it, as `<task id>=<line>`
    /// ([`super::provider::reported`]), for its failure to name (realm @nick/craft, node #639).
    pub(crate) host_errors: Vec<String>,
    /// No task of the round answered.
    pub(crate) all_died: bool,
    /// Round degraded notes already persisted via `noted::set_aside` (`prepare()` and
    /// `AnsweredRefused`).
    pub(crate) kept_degraded: Vec<String>,
    /// Distinct task-ledger append failures seen during the round.
    pub(crate) ledger_errors: Vec<String>,
}

/// The host's backend with each request's deadline, started only while no task has stopped the run.
struct Gated<B> {
    inner: B,
    host: Host,
    deadlines: HashMap<String, Duration>,
    ledger: Arc<RoundLedger>,
    stopped: AtomicBool,
}

impl<B: AgentBackend> AgentBackend for Gated<B> {
    async fn run(&self, request: &AgentRequest) -> Result<AgentReply, AgentError> {
        if self.stopped.load(Ordering::SeqCst) {
            return Err(AgentError::NotStarted);
        }
        self.ledger.record_launch(&request.label);
        let deadline = self
            .deadlines
            .get(&request.label)
            .copied()
            .unwrap_or_else(|| deadline_of(None));
        let ran = tokio::time::timeout(deadline, self.inner.run(request))
            .await
            .unwrap_or(Err(AgentError::TimedOut(deadline)));
        if let Err(e) = &ran
            && super::outcome::stops(&self.host, e)
        {
            self.stopped.store(true, Ordering::SeqCst);
        }
        ran
    }
}

/// Persists degraded notes via `noted::set_aside` before any recoverable answer lands on disk so a
/// hard stop cannot lose them on resume (realm @nick/craft, node #1051).
fn persist_degraded_notes(run: &Path, notes: &[String], log: &dyn Fn(&str)) -> Vec<String> {
    if notes.is_empty() {
        return Vec::new();
    }
    if let Err(e) = craft_step::noted::set_aside(run, notes) {
        let why = craft_step::left::chain(&e);
        log(&format!(
            "⚠️ the round's degraded notes could not be kept for the resume ({why}); a resumed run will not say them: {}",
            notes.join(" | ")
        ));
        return Vec::new();
    }
    notes.to_vec()
}

/// Runs `tasks` through `backend` under `pace`, their answers written to their answer files.
pub(crate) async fn run_round<B: AgentBackend + 'static>(
    backend: B,
    run: &Path,
    (tasks, round): (&[Task], usize),
    ctx: &RoundCtx<'_>,
    pace: &mut Pace,
) -> RoundResult {
    let prepared = prepare(tasks, ctx);
    let notes = prepared.notes(round, ctx.host.name());
    let mut kept_degraded = persist_degraded_notes(run, &notes, ctx.log);
    let Prepared {
        requests,
        ran,
        mut outcomes,
        placed: asked,
        ..
    } = prepared;
    let deadlines = tasks
        .iter()
        .map(|t| {
            let d = ctx
                .deadline
                .unwrap_or_else(|| deadline_of(t.kind.as_deref()));
            (t.id.clone(), d)
        })
        .collect();
    let ledger = RoundLedger::new(run, ctx.host.clone(), tasks, &ran, &asked);
    let gated = Arc::new(Gated {
        inner: backend,
        host: ctx.host.clone(),
        deadlines,
        ledger: Arc::clone(&ledger),
        stopped: AtomicBool::new(false),
    });
    let named = Named::of(&requests, &ran, tasks);
    let (events, heard) = tokio::sync::mpsc::unbounded_channel();
    let mut stop = ctx.stop.clone();
    let stopped = async move {
        // A sender gone without a signal never stops the round.
        if stop.wait_for(Option::is_some).await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    let host = ctx.host;
    let refused = |o: &Result<AgentReply, AgentError>| super::rate::refusal_of(host, o);
    let on_refused = |index: usize, spent: Spent| {
        if let Some(&i) = ran.get(index)
            && let Some(task) = tasks.get(i)
        {
            ledger.record_refused(&task.id, spent);
        }
    };
    let (batch, heard) = tokio::join!(
        run_paced(gated, requests, pace, &refused, events, stopped),
        watch(heard, &named, ctx.emit, ctx.log, &on_refused)
    );
    let replies = stopped_replies(batch, &heard.started);
    let gave_up = gave_up_of(&heard.refused, &ran);
    let (host_errors, refused_kept) = finish_replies(
        run,
        tasks,
        (ran, replies, &asked),
        (&gave_up, &ledger, ctx),
        &mut outcomes,
    );
    kept_degraded.extend(refused_kept);
    let mut r = gather(tasks, &outcomes, notes, ctx.host.name(), ctx.log);
    r.kept_degraded = kept_degraded;
    r.ledger_errors = ledger.take_errors();
    r.host_errors = host_errors;
    for note in &r.degraded {
        (ctx.emit)(Event::Degraded { note: note.clone() });
    }
    if let Some(text) = &r.limit {
        (ctx.emit)(Event::UsageLimit { text: text.clone() });
    }
    r
}

/// Records all completion attempts, persists `AnsweredRefused` degraded notes via
/// `noted::set_aside`, and only then writes recoverable answer files to disk.
fn finish_replies(
    run: &Path,
    tasks: &[Task],
    (ran, replies, asked): (Vec<usize>, Vec<Result<AgentReply, AgentError>>, &[Placed]),
    (gave_up, ledger, ctx): (&BTreeMap<usize, Spent>, &RoundLedger, &RoundCtx<'_>),
    outcomes: &mut BTreeMap<usize, Outcome>,
) -> (Vec<String>, Vec<String>) {
    let mut planned = Vec::with_capacity(ran.len());
    for ((i, reply), placed) in ran.into_iter().zip(replies).zip(asked) {
        if let Some(task) = tasks.get(i) {
            let said = said_of(&reply, gave_up.get(&i));
            let reported = reply
                .as_ref()
                .err()
                .and_then(|e| super::provider::reported(ctx.host, e));
            let plan = plan_outcome(task, reply, ctx.host);
            ledger.record_completion(task, placed, &said, &plan.outcome);
            planned.push((i, task, plan, reported));
        }
    }
    let refused: Vec<(&str, &[String])> = planned
        .iter()
        .filter_map(|(_, task, plan, _)| match &plan.outcome {
            Outcome::AnsweredRefused(denials) => Some((task.label.as_str(), denials.as_slice())),
            Outcome::Answered
            | Outcome::Abandoned
            | Outcome::Limit(_)
            | Outcome::Login(_)
            | Outcome::Gone(_)
            | Outcome::Unanswered { .. }
            | Outcome::NotStarted
            | Outcome::Blocked(_) => None,
        })
        .collect();
    let refused_kept =
        persist_degraded_notes(run, &refused_notes(ctx.host.name(), &refused), ctx.log);
    let mut host_errors = Vec::new();
    for (i, task, plan, reported) in planned {
        let o = plan.write(task);
        host_errors.extend(host_error(&task.id, &o, reported));
        outcomes.insert(i, o);
    }
    (host_errors, refused_kept)
}

/// Each request's outcome; when a stop cut the batch short, one whose run it cut off failed as
/// stopped, and one whose run had not started — still waiting, or asked again after a refusal —
/// never started, no process of its own (`started`, the requests whose last run started).
fn stopped_replies(batch: Batch, started: &BTreeSet<usize>) -> Vec<Result<AgentReply, AgentError>> {
    match batch {
        Batch::Complete(replies) => replies,
        Batch::Stopped(slots) => slots
            .into_iter()
            .enumerate()
            .map(|(index, s)| {
                s.unwrap_or_else(|| {
                    Err(if started.contains(&index) {
                        AgentError::Failed {
                            subtype: "stopped".into(),
                        }
                    } else {
                        AgentError::NotStarted
                    })
                })
            })
            .collect(),
    }
}

/// What a run said of itself; the run the pace gave up on, whose outcome is the give-up, by what
/// its refusal said it spent (`gave_up`).
fn said_of(reply: &Result<AgentReply, AgentError>, gave_up: Option<&Spent>) -> Said {
    match (reply, gave_up) {
        (Err(AgentError::RateRefused(_)), Some(spent)) => Said::from(*spent),
        _ => Said::of(reply),
    }
}

/// What the run the pace gave up on spent, by the index of the task its request ran for.
fn gave_up_of(set_aside: &[Refused], ran: &[usize]) -> BTreeMap<usize, Spent> {
    let mut gave_up = BTreeMap::new();
    for &(index, spent, again) in set_aside {
        if !again && let Some(&i) = ran.get(index) {
            gave_up.insert(i, spent);
        }
    }
    gave_up
}

/// The `<task id>=<line>` the binary is told of the error `reported` for task `id`, only when it
/// gave no answer and is to be asked again: a task that stopped the run (the usage limit, a
/// missing login) or answered names none (realm @nick/craft, node #639).
fn host_error(id: &str, outcome: &Outcome, reported: Option<String>) -> Option<String> {
    let line = reported?;
    matches!(outcome, Outcome::Unanswered { .. }).then(|| format!("{id}={line}"))
}

/// The round's result from each task's outcome, the tasks never started left out; the tasks that
/// answered though `host` refused them tool uses said degraded together, each refusal once.
fn gather(
    tasks: &[Task],
    outcomes: &BTreeMap<usize, Outcome>,
    degraded: Vec<String>,
    host: &str,
    log: &dyn Fn(&str),
) -> RoundResult {
    let mut r = RoundResult {
        degraded,
        ..RoundResult::default()
    };
    let mut answered = false;
    let mut refused: Vec<(&str, &[String])> = Vec::new();
    for (i, o) in outcomes {
        let Some(task) = tasks.get(*i) else { continue };
        if !matches!(o, Outcome::NotStarted) {
            r.dispatched += 1;
        }
        if let Some(line) = o.log_line() {
            log(&format!("⚠️ task {}: {line}", task.label));
        }
        match o {
            Outcome::Answered => answered = true,
            Outcome::AnsweredRefused(denials) => {
                answered = true;
                refused.push((&task.label, denials));
            }
            Outcome::Abandoned => r.abandoned.push(task.id.clone()),
            Outcome::Limit(text) => {
                r.limit.get_or_insert_with(|| text.clone());
            }
            // Both stop the run before the submit, to be resumed (drive.rs).
            Outcome::Login(why) | Outcome::Gone(why) => {
                r.login.get_or_insert_with(|| why.clone());
            }
            Outcome::Unanswered { said, wrote, .. } => {
                r.errors.extend(said.clone());
                if let Some(line) = wrote {
                    r.died.push(format!("{}={line}", task.id));
                }
            }
            Outcome::Blocked(why) => r.blocked.push(why.clone()),
            Outcome::NotStarted => {}
        }
    }
    r.degraded.extend(refused_notes(host, &refused));
    if let Some(limit) = &r.limit {
        log(&format!(
            "⛔ {} — no further task is started; the run reports what it has as INCOMPLETE",
            super::provider::stop_cause(limit)
        ));
    }
    r.all_died = r.dispatched > 0 && !answered;
    r
}

#[cfg(test)]
#[path = "round_tests.rs"]
mod tests;
