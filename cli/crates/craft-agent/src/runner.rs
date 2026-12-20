//! Many agents under a concurrency cap, each one's start and end reported on a channel, paced per
//! model against a provider's request-rate refusals ([`crate::pace`]; realm @nick/craft, node #889).

use std::collections::{HashMap, VecDeque};
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::mpsc;
use tokio::task::JoinSet;
use tokio::time::Instant;

use crate::pace::{FREE_ASKS_AGAIN, Pace, Paced, Refusal};
use crate::{AgentBackend, AgentError, AgentReply, AgentRequest, Spent};

/// What happened to the request at `index` of the batch.
#[derive(Debug, Clone, PartialEq)]
pub enum RunEvent {
    Started {
        index: usize,
    },
    Finished {
        index: usize,
        reply: AgentReply,
    },
    Failed {
        index: usize,
        error: String,
    },
    /// The run at `index` was refused for its request rate, and its outcome set aside: asked
    /// again (`again`), or replaced by the batch's give-up. `spent`, what its host still said it
    /// spent, the only trace of that process past this event (realm @nick/craft, node #892).
    Refused {
        index: usize,
        spent: Spent,
        again: bool,
    },
    /// The runs of `model` (`None`: the host's own) the batch keeps in flight moved from `from` to
    /// `to` — or stayed at one — `wait` before its next start after a refusal (`said`).
    Paced {
        model: Option<String>,
        from: usize,
        to: usize,
        wait: Option<Duration>,
        said: Option<String>,
    },
}

/// How a batch ended: every run done, or stopped with the runs that had finished by then.
#[derive(Debug)]
pub enum Batch {
    Complete(Vec<Result<AgentReply, AgentError>>),
    /// Request order; `None` for a run that was cut off or never started.
    Stopped(Vec<Option<Result<AgentReply, AgentError>>>),
}

/// Runs every request, at most `concurrency` at once, and returns the outcomes in request order.
/// Events go to `events`; a closed receiver does not stop the runs.
///
/// # Panics
/// Re-raises a panic from a backend's run.
pub async fn run_all<B>(
    backend: Arc<B>,
    requests: Vec<AgentRequest>,
    concurrency: NonZeroUsize,
    events: mpsc::UnboundedSender<RunEvent>,
) -> Vec<Result<AgentReply, AgentError>>
where
    B: AgentBackend + 'static,
{
    match run_until(
        backend,
        requests,
        concurrency,
        events,
        std::future::pending(),
    )
    .await
    {
        Batch::Complete(outcomes) => outcomes,
        // `pending` never resolves, so nothing stops the batch.
        Batch::Stopped(slots) => slots.into_iter().flatten().collect(),
    }
}

/// [`run_all`], cut short when `stop` resolves first: every run still going is cancelled and
/// awaited before this returns, so a backend's resources are dropped by then — the `claude-code`
/// backend's process group (the subprocess and what stays in its group) is sent SIGTERM, then
/// SIGKILL after a short grace, which [`crate::settle_stops`] waits out before the process exits
/// (on unix; elsewhere only the subprocess itself is killed). What claude starts in a session of
/// its own, as it does each Bash-tool command, is left to claude.
///
/// # Panics
/// Re-raises a panic from a backend's run.
pub async fn run_until<B, S>(
    backend: Arc<B>,
    requests: Vec<AgentRequest>,
    concurrency: NonZeroUsize,
    events: mpsc::UnboundedSender<RunEvent>,
    stop: S,
) -> Batch
where
    B: AgentBackend + 'static,
    S: Future<Output = ()>,
{
    let mut pace = Pace::new(concurrency);
    run_paced(backend, requests, &mut pace, &|_| None, events, stop).await
}

/// [`run_until`] under `pace`: at most its ceiling in flight, and of each model at most its lane's
/// width.
///
/// A request's model is its own, `""` for the backend's. This call is one batch of the pace's rule
/// (`crate::pace`): an outcome `refused` reads as a provider's refusal for its request rate holds
/// its lane; within the request's free asks in this batch it is no outcome and the request is asked
/// again first, no attempt spent; past them the refusal is its outcome, a failure as any other.
/// The counts toward giving up start afresh here ([`Pace::begin_batch`]). Once the pace gives up,
/// that request's outcome is [`AgentError::RateRefused`] and no other starts (each one not started
/// [`AgentError::NotStarted`]). A run in flight is never cut when its
/// lane narrows. An accepted request widens it in time ([`Pace::accepted`]); each move is a
/// [`RunEvent::Paced`].
///
/// # Panics
/// Re-raises a panic from a backend's run.
pub async fn run_paced<B, S>(
    backend: Arc<B>,
    requests: Vec<AgentRequest>,
    pace: &mut Pace,
    refused: &dyn Fn(&Result<AgentReply, AgentError>) -> Option<Refusal>,
    events: mpsc::UnboundedSender<RunEvent>,
    stop: S,
) -> Batch
where
    B: AgentBackend + 'static,
    S: Future<Output = ()>,
{
    pace.begin_batch();
    let mut s = Sched::new(backend, requests, pace, events);
    let mut stop = std::pin::pin!(stop);
    loop {
        // One reading of the clock for the pass: a hold that ends between the starts and the
        // wake would otherwise start nothing and set no wake, and the batch would never move.
        let now = s.pace.now();
        if !s.halted {
            s.fill(now);
        }
        if s.tasks.is_empty() && (s.halted || s.queue.is_empty()) {
            return Batch::Complete(s.finish());
        }
        let wake = s.wake(now);
        tokio::select! {
            biased;
            joined = s.tasks.join_next(), if !s.tasks.is_empty() => match joined {
                Some(Ok((index, epoch, outcome))) => s.settle(refused, (index, epoch), outcome),
                Some(Err(e)) => std::panic::resume_unwind(e.into_panic()),
                None => {}
            },
            () = &mut stop => {
                s.tasks.shutdown().await;
                return Batch::Stopped(s.slots);
            }
            () = tokio::time::sleep_until(wake.unwrap_or_else(Instant::now)), if wake.is_some() => {}
        }
    }
}

type Ran = (usize, u64, Result<AgentReply, AgentError>);

/// A batch in flight: what waits, what runs, what came of each.
struct Sched<'p, B> {
    backend: Arc<B>,
    requests: Vec<Arc<AgentRequest>>,
    /// Each request's model, as its lane is named.
    models: Vec<String>,
    /// The requests not yet started, or asked again, in the order they start.
    queue: VecDeque<usize>,
    /// The runs in flight, by model and in all.
    flying: HashMap<String, usize>,
    total: usize,
    tasks: JoinSet<Ran>,
    slots: Vec<Option<Result<AgentReply, AgentError>>>,
    pace: &'p mut Pace,
    events: mpsc::UnboundedSender<RunEvent>,
    /// The pace gave up: nothing more starts.
    halted: bool,
    /// How many free asks each request used in this batch, by its index.
    free_asks: Vec<u32>,
}

impl<'p, B: AgentBackend + 'static> Sched<'p, B> {
    fn new(
        backend: Arc<B>,
        requests: Vec<AgentRequest>,
        pace: &'p mut Pace,
        events: mpsc::UnboundedSender<RunEvent>,
    ) -> Self {
        let models = requests
            .iter()
            .map(|r| r.model.clone().unwrap_or_default())
            .collect();
        let count = requests.len();
        Self {
            backend,
            requests: requests.into_iter().map(Arc::new).collect(),
            models,
            queue: (0..count).collect(),
            flying: HashMap::new(),
            total: 0,
            tasks: JoinSet::new(),
            slots: (0..count).map(|_| None).collect(),
            pace,
            events,
            halted: false,
            free_asks: vec![0; count],
        }
    }

    fn model(&self, index: usize) -> &str {
        self.models.get(index).map_or("", String::as_str)
    }

    fn in_flight(&self, model: &str) -> usize {
        self.flying.get(model).copied().unwrap_or(0)
    }

    /// Starts each waiting request, in order, that its lane and the ceiling have room for now.
    fn fill(&mut self, now: Instant) {
        let mut kept = VecDeque::with_capacity(self.queue.len());
        while let Some(index) = self.queue.pop_front() {
            let model = self.model(index);
            let room = self.total < self.pace.ceiling().get()
                && self.in_flight(model) < self.pace.width(model)
                && self.pace.held_until(model, now).is_none();
            if room {
                self.launch(index);
            } else {
                kept.push_back(index);
            }
        }
        self.queue = kept;
    }

    fn launch(&mut self, index: usize) {
        let model = self.model(index).to_owned();
        let epoch = self.pace.epoch(&model);
        *self.flying.entry(model).or_default() += 1;
        self.total += 1;
        let Some(request) = self.requests.get(index).map(Arc::clone) else {
            return;
        };
        let (backend, events) = (Arc::clone(&self.backend), self.events.clone());
        self.tasks.spawn(async move {
            // A gone receiver means nobody watches; the run goes on.
            let _unwatched = events.send(RunEvent::Started { index });
            (index, epoch, backend.run(&request).await)
        });
    }

    /// When the first lane holding a waiting request may start again, as of `now` — the moment
    /// [`Self::fill`] started what it could — while nothing else would wake the batch sooner than
    /// a run's end.
    fn wake(&self, now: Instant) -> Option<Instant> {
        if self.halted {
            return None;
        }
        self.queue
            .iter()
            .filter_map(|i| self.pace.held_until(self.model(*i), now))
            .min()
    }

    /// One run's end: asked again on a rate refusal, else its outcome kept and said.
    fn settle(
        &mut self,
        refused: &dyn Fn(&Result<AgentReply, AgentError>) -> Option<Refusal>,
        (index, epoch): (usize, u64),
        outcome: Result<AgentReply, AgentError>,
    ) {
        let model = self.model(index).to_owned();
        let in_flight = self.in_flight(&model);
        if let Some(n) = self.flying.get_mut(&model) {
            *n = n.saturating_sub(1);
        }
        self.total = self.total.saturating_sub(1);
        let started = !matches!(outcome, Err(AgentError::NotStarted));
        if let Some(refusal) = refused(&outcome).filter(|_| started) {
            self.again(&model, (index, epoch, in_flight), refusal, outcome);
            return;
        }
        // Only an answer is a request the provider took: a failure neither widens the lane nor
        // ends its refusals in a row.
        if outcome.is_ok()
            && let Some((from, to)) = self.pace.accepted(&model)
        {
            self.paced(&model, (from, to), None, None);
        }
        self.kept(index, outcome);
    }

    /// A refused run, by the pace's rule (`crate::pace`): within its request's free asks in this
    /// batch, the lane slows ([`Pace::refused`]) and it is asked again first, a refusal at the
    /// lane's current rate using a free ask; past them, the lane is held ([`Pace::held`]) and the
    /// refusal kept as the run's failure, an attempt spent. Once the pace gives up, the batch's
    /// stop.
    fn again(
        &mut self,
        model: &str,
        (index, epoch, in_flight): (usize, u64, usize),
        r: Refusal,
        outcome: Result<AgentReply, AgentError>,
    ) {
        let now = self.pace.now();
        let width = self.pace.width(model);
        if self.free_asks_used(index) >= FREE_ASKS_AGAIN {
            let wait = self.pace.held(model, &r, now);
            self.kept(index, outcome);
            self.paced(model, (width, width), Some(wait), Some(r.said));
            return;
        }
        let paced = self.pace.refused(model, epoch, in_flight, &r, now);
        let spent = Spent::of(&outcome);
        let again = paced != Paced::GaveUp;
        let _unwatched = self.events.send(RunEvent::Refused {
            index,
            spent,
            again,
        });
        if !again {
            self.halted = true;
            self.kept(index, Err(AgentError::RateRefused(r.said)));
            return;
        }
        let _unwatched = self.events.send(RunEvent::Failed {
            index,
            error: format!("refused for its request rate, asked again: {}", r.said),
        });
        if let Paced::Slowed { from, to, wait } = paced {
            if let Some(used) = self.free_asks.get_mut(index) {
                *used += 1;
            }
            self.paced(model, (from, to), Some(wait), Some(r.said));
        }
        self.queue.push_front(index);
    }

    /// How many free asks the request at `index` used in this batch.
    fn free_asks_used(&self, index: usize) -> u32 {
        self.free_asks.get(index).copied().unwrap_or(0)
    }

    fn paced(
        &self,
        model: &str,
        (from, to): (usize, usize),
        wait: Option<Duration>,
        said: Option<String>,
    ) {
        let _unwatched = self.events.send(RunEvent::Paced {
            model: (!model.is_empty()).then(|| model.to_owned()),
            from,
            to,
            wait,
            said,
        });
    }

    fn kept(&mut self, index: usize, outcome: Result<AgentReply, AgentError>) {
        let event = match &outcome {
            Ok(reply) => RunEvent::Finished {
                index,
                reply: reply.clone(),
            },
            Err(e) => RunEvent::Failed {
                index,
                error: e.to_string(),
            },
        };
        let _unwatched = self.events.send(event);
        if let Some(slot) = self.slots.get_mut(index) {
            *slot = Some(outcome);
        }
    }

    /// Every outcome in request order, one never started [`AgentError::NotStarted`].
    fn finish(self) -> Vec<Result<AgentReply, AgentError>> {
        self.slots
            .into_iter()
            .map(|s| s.unwrap_or(Err(AgentError::NotStarted)))
            .collect()
    }
}

#[cfg(test)]
#[path = "runner_paced_tests.rs"]
mod paced_tests;

#[cfg(test)]
#[path = "runner_spent_tests.rs"]
mod spent_tests;

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use super::*;
    use crate::Usage;

    /// Sleeps, counting how many runs overlap; a label starting with `fail` fails, one starting
    /// with `slow` takes an hour.
    #[derive(Default)]
    struct Fake {
        active: AtomicUsize,
        peak: AtomicUsize,
    }

    impl AgentBackend for Fake {
        async fn run(&self, request: &AgentRequest) -> Result<AgentReply, AgentError> {
            let now = self.active.fetch_add(1, Ordering::SeqCst) + 1;
            self.peak.fetch_max(now, Ordering::SeqCst);
            let pause = if request.label.starts_with("slow") {
                Duration::from_secs(3600)
            } else {
                Duration::from_millis(10)
            };
            tokio::time::sleep(pause).await;
            self.active.fetch_sub(1, Ordering::SeqCst);
            if request.label.starts_with("fail") {
                return Err(AgentError::NotYet { backend: "fake" });
            }
            Ok(AgentReply {
                structured: None,
                text: Some(request.label.clone()),
                usage: Some(Usage {
                    output: 1,
                    ..Usage::default()
                }),
                cost_usd: Some(0.5),
                denials: Vec::new(),
                identity: None,
            })
        }
    }

    fn req(label: &str) -> AgentRequest {
        AgentRequest {
            label: label.into(),
            agent: None,
            prompt: String::new(),
            model: None,
            thinking: None,
            schema: None,
            allowed_tools: Vec::new(),
            cwd: PathBuf::from("."),
            needs_skills: true,
            extra_read_files: Vec::new(),
            extra_read_dirs: Vec::new(),
        }
    }

    #[tokio::test(start_paused = true)]
    async fn never_more_than_the_cap_at_once_and_outcomes_in_request_order() {
        let fake = Arc::new(Fake::default());
        let labels = ["a", "b", "fail-c", "d", "e", "f", "g"];
        let (tx, mut rx) = mpsc::unbounded_channel();
        let out = run_all(
            Arc::clone(&fake),
            labels.iter().map(|l| req(l)).collect(),
            NonZeroUsize::new(3).unwrap(),
            tx,
        )
        .await;

        assert_eq!(fake.peak.load(Ordering::SeqCst), 3);
        let texts: Vec<_> = out
            .iter()
            .map(|o| o.as_ref().ok().and_then(|r| r.text.clone()))
            .collect();
        assert_eq!(
            texts,
            ["a", "b", "", "d", "e", "f", "g"].map(|s| (!s.is_empty()).then(|| s.to_owned()))
        );
        assert!(matches!(out[2], Err(AgentError::NotYet { .. })));

        let mut started = 0;
        let mut ended = 0;
        while let Ok(event) = rx.try_recv() {
            match event {
                RunEvent::Started { .. } => started += 1,
                RunEvent::Finished { .. } | RunEvent::Failed { .. } => ended += 1,
                RunEvent::Paced { .. } | RunEvent::Refused { .. } => {
                    panic!("an unpaced batch moved its pace")
                }
            }
        }
        assert_eq!((started, ended), (labels.len(), labels.len()));
    }

    #[tokio::test(start_paused = true)]
    async fn a_dropped_receiver_does_not_stop_the_runs() {
        let (tx, rx) = mpsc::unbounded_channel();
        drop(rx);
        let out = run_all(
            Arc::new(Fake::default()),
            vec![req("a"), req("b")],
            NonZeroUsize::MIN,
            tx,
        )
        .await;
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(Result::is_ok));
    }

    #[tokio::test(start_paused = true)]
    async fn a_stop_cancels_the_runs_still_going_and_keeps_the_finished() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let fake = Arc::new(Fake::default());
        let batch = run_until(
            Arc::clone(&fake),
            vec![req("a"), req("slow-b")],
            NonZeroUsize::new(2).unwrap(),
            tx,
            tokio::time::sleep(Duration::from_secs(1)),
        )
        .await;
        let Batch::Stopped(slots) = batch else {
            panic!("the batch was not stopped: {batch:?}");
        };
        assert_eq!(slots.len(), 2);
        assert_eq!(
            slots[0]
                .as_ref()
                .and_then(|o| o.as_ref().ok())
                .and_then(|r| r.text.clone()),
            Some("a".to_owned())
        );
        assert!(slots[1].is_none());
        // The cancelled run was dropped mid-sleep, so it never left.
        assert_eq!(fake.active.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_stop_that_never_comes_lets_the_batch_complete() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let batch = run_until(
            Arc::new(Fake::default()),
            vec![req("a")],
            NonZeroUsize::MIN,
            tx,
            std::future::pending(),
        )
        .await;
        assert!(
            matches!(batch, Batch::Complete(ref v) if v.len() == 1),
            "{batch:?}"
        );
    }
}
