//! The runner under a pace, against a stand-in provider that refuses for its request rate (realm
//! @nick/craft, node #889). Tokio's clock is paused: a wait costs no real time.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::*;
use crate::Usage;

/// A provider that refuses a request of a model while more than its cap of that model are in
/// flight (each other request takes `work`), says `hint` seconds when it refuses, and with `once`
/// refuses the first request whatever its cap; `script`, while it lasts, says how each request
/// ends: `refuse`, `fail` (an ordinary failure) or `ok`.
struct Provider {
    caps: HashMap<String, usize>,
    work: Duration,
    hint: Option<u64>,
    once: AtomicBool,
    script: std::sync::Mutex<VecDeque<&'static str>>,
    active: std::sync::Mutex<HashMap<String, usize>>,
    peak: AtomicUsize,
    /// The most requests in flight at once, over every model.
    peak_all: AtomicUsize,
    busy: AtomicUsize,
    refusals: AtomicUsize,
}

impl Provider {
    fn capped(cap: usize) -> Self {
        Self::models(&[("", cap)])
    }

    fn models(caps: &[(&str, usize)]) -> Self {
        Self {
            caps: caps.iter().map(|(m, c)| ((*m).to_owned(), *c)).collect(),
            work: Duration::from_secs(60),
            hint: None,
            once: AtomicBool::new(false),
            script: std::sync::Mutex::default(),
            active: std::sync::Mutex::default(),
            peak: AtomicUsize::new(0),
            peak_all: AtomicUsize::new(0),
            busy: AtomicUsize::new(0),
            refusals: AtomicUsize::new(0),
        }
    }

    /// One more in flight of `model`, and how many are then.
    fn enter(&self, model: &str, by: isize) -> usize {
        let mut active = self.active.lock().unwrap();
        let n = active.entry(model.to_owned()).or_default();
        *n = n.checked_add_signed(by).unwrap();
        *n
    }
}

impl AgentBackend for Provider {
    async fn run(&self, request: &AgentRequest) -> Result<AgentReply, AgentError> {
        let model = request.model.clone().unwrap_or_default();
        let now = self.enter(&model, 1);
        let cap = self.caps.get(&model).copied().unwrap_or(usize::MAX);
        let scripted = self.script.lock().unwrap().pop_front();
        if scripted == Some("fail") {
            tokio::time::sleep(Duration::from_millis(10)).await;
            self.enter(&model, -1);
            return Err(AgentError::Quit {
                code: Some(1),
                stderr: "boom".into(),
                stdout: String::new(),
                errors: Vec::new(),
            });
        }
        let refuse = scripted.map_or(now > cap, |s| s == "refuse");
        if refuse || self.once.swap(false, Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(10)).await;
            self.enter(&model, -1);
            self.refusals.fetch_add(1, Ordering::SeqCst);
            let hint = self.hint.map_or(String::new(), |s| format!("; retry {s}"));
            return Err(AgentError::Quit {
                code: Some(1),
                stderr: format!("429 Too Many Requests{hint}"),
                stdout: String::new(),
                errors: Vec::new(),
            });
        }
        self.peak.fetch_max(now, Ordering::SeqCst);
        let all = self.busy.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak_all.fetch_max(all, Ordering::SeqCst);
        tokio::time::sleep(self.work).await;
        self.busy.fetch_sub(1, Ordering::SeqCst);
        self.enter(&model, -1);
        Ok(AgentReply {
            structured: None,
            text: Some(request.label.clone()),
            usage: Usage::default(),
            cost_usd: 0.0,
            denials: Vec::new(),
            identity: None,
        })
    }
}

/// A `429` failure as a refusal, its `retry <n>` as the hint.
fn refused(o: &Result<AgentReply, AgentError>) -> Option<Refusal> {
    let Err(AgentError::Quit { stderr, .. }) = o else {
        return None;
    };
    stderr.contains("429").then(|| Refusal {
        said: stderr.clone(),
        hint: stderr
            .split("retry ")
            .nth(1)
            .and_then(|s| s.parse().ok())
            .map(Duration::from_secs),
    })
}

fn req(label: String, model: Option<&str>) -> AgentRequest {
    AgentRequest {
        label,
        agent: None,
        prompt: String::new(),
        model: model.map(str::to_owned),
        thinking: None,
        schema: None,
        allowed_tools: Vec::new(),
        cwd: PathBuf::from("."),
    }
}

fn reqs(n: usize) -> Vec<AgentRequest> {
    (0..n).map(|i| req(format!("r{i}"), None)).collect()
}

fn none(_: u64) -> u64 {
    0
}

fn pace(ceiling: usize) -> Pace {
    Pace::new(NonZeroUsize::new(ceiling).unwrap()).jittered(none)
}

/// The batch's outcomes and every event it sent.
async fn paced(
    provider: &Arc<Provider>,
    requests: Vec<AgentRequest>,
    pace: &mut Pace,
    stop: impl Future<Output = ()>,
) -> (Batch, Vec<RunEvent>) {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let batch = run_paced(Arc::clone(provider), requests, pace, &refused, tx, stop).await;
    let mut events = Vec::new();
    while let Ok(e) = rx.try_recv() {
        events.push(e);
    }
    (batch, events)
}

fn complete(batch: Batch) -> Vec<Result<AgentReply, AgentError>> {
    match batch {
        Batch::Complete(v) => v,
        Batch::Stopped(_) => panic!("the batch was stopped"),
    }
}

fn moves(events: &[RunEvent]) -> Vec<(Option<String>, usize, usize)> {
    events
        .iter()
        .filter_map(|e| match e {
            RunEvent::Paced {
                model, from, to, ..
            } => Some((model.clone(), *from, *to)),
            RunEvent::Started { .. } | RunEvent::Finished { .. } | RunEvent::Failed { .. } => None,
        })
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_batch_settles_at_the_width_the_provider_takes_and_spends_no_attempt_on_a_refusal() {
    let provider = Arc::new(Provider::capped(4));
    let mut pace = pace(8);
    let began = Instant::now();
    let (batch, events) = paced(&provider, reqs(40), &mut pace, std::future::pending()).await;
    let took = began.elapsed();
    let out = complete(batch);
    // Every request answered: a refusal was asked again, never handed back as a failure.
    assert!(out.iter().all(Result::is_ok), "{out:?}");
    assert!(provider.refusals.load(Ordering::SeqCst) >= 4);
    assert_eq!(provider.peak.load(Ordering::SeqCst), 4);
    // No run in flight was cut when its lane narrowed.
    assert_eq!(provider.busy.load(Ordering::SeqCst), 0);
    // About tasks ÷ width: four at a time take 600 s, one at a time 2400 s.
    let ideal = Duration::from_mins(40 / 4);
    assert!(took >= ideal && took < ideal * 3 / 2, "{took:?}");
    let moved = moves(&events);
    assert!(moved.iter().any(|(_, from, to)| to < from), "{moved:?}");
    assert!(moved.iter().any(|(_, from, to)| to > from), "{moved:?}");
    assert!(moved.iter().all(|(m, _, to)| m.is_none() && *to <= 5));
    assert!((2..=5).contains(&pace.width("")), "{}", pace.width(""));
}

#[tokio::test(start_paused = true)]
async fn a_refusal_that_keeps_coming_at_one_gives_up_and_starts_nothing_more() {
    let provider = Arc::new(Provider::capped(0));
    let mut pace = pace(4);
    let began = Instant::now();
    let (batch, events) = paced(&provider, reqs(6), &mut pace, std::future::pending()).await;
    let out = complete(batch);
    let gave_up: Vec<_> = out
        .iter()
        .filter(|o| matches!(o, Err(AgentError::RateRefused(said)) if said.contains("429")))
        .collect();
    assert_eq!(gave_up.len(), 1, "{out:?}");
    let not_started = out
        .iter()
        .filter(|o| matches!(o, Err(AgentError::NotStarted)))
        .count();
    assert_eq!(not_started, 5, "{out:?}");
    assert!(
        began.elapsed() < crate::pace::GIVE_UP_WAIT,
        "{:?}",
        began.elapsed()
    );
    assert_eq!(pace.width(""), 1);
    let failed = events
        .iter()
        .filter(|e| matches!(e, RunEvent::Failed { error, .. } if error.starts_with("the provider kept refusing")))
        .count();
    assert_eq!(failed, 1);
}

#[tokio::test(start_paused = true)]
async fn the_providers_hint_holds_the_next_start() {
    let mut provider = Provider::capped(9);
    provider.hint = Some(30);
    provider.work = Duration::from_secs(1);
    provider.once = AtomicBool::new(true);
    let provider = Arc::new(provider);
    let began = Instant::now();
    let (batch, events) = paced(&provider, reqs(1), &mut pace(4), std::future::pending()).await;
    assert!(complete(batch).iter().all(Result::is_ok));
    let took = began.elapsed();
    assert!(
        took >= Duration::from_secs(31) && took < Duration::from_secs(32),
        "{took:?}"
    );
    let wait = events.iter().find_map(|e| match e {
        RunEvent::Paced { wait, said, .. } => Some((*wait, said.clone())),
        RunEvent::Started { .. } | RunEvent::Finished { .. } | RunEvent::Failed { .. } => None,
    });
    assert_eq!(
        wait,
        Some((
            Some(Duration::from_secs(30)),
            Some("429 Too Many Requests; retry 30".to_owned())
        ))
    );
}

#[tokio::test(start_paused = true)]
async fn a_resumed_pace_starts_at_its_saved_width() {
    let provider = Arc::new(Provider::capped(99));
    let mut pace = Pace::resumed(NonZeroUsize::new(8).unwrap(), [(String::new(), 2)]);
    let (batch, events) = paced(&provider, reqs(6), &mut pace, std::future::pending()).await;
    assert!(complete(batch).iter().all(Result::is_ok));
    let before_first_end = events
        .iter()
        .take_while(|e| !matches!(e, RunEvent::Finished { .. }))
        .filter(|e| matches!(e, RunEvent::Started { .. }))
        .count();
    assert_eq!(before_first_end, 2);
    assert!(provider.peak.load(Ordering::SeqCst) <= 3);
}

#[tokio::test(start_paused = true)]
async fn each_model_is_paced_in_its_own_lane() {
    let provider = Arc::new(Provider::models(&[("slow", 1), ("fast", 99)]));
    let requests = (0..4)
        .map(|i| req(format!("s{i}"), Some("slow")))
        .chain((0..4).map(|i| req(format!("f{i}"), Some("fast"))))
        .collect();
    let mut pace = pace(8);
    let (batch, events) = paced(&provider, requests, &mut pace, std::future::pending()).await;
    assert!(complete(batch).iter().all(Result::is_ok));
    let moved = moves(&events);
    assert!(!moved.is_empty());
    assert!(
        moved.iter().all(|(m, _, _)| m.as_deref() == Some("slow")),
        "{moved:?}"
    );
    assert_eq!(pace.width("fast"), 8);
}

#[tokio::test(start_paused = true)]
async fn a_stop_during_a_wait_ends_the_batch_at_once() {
    let mut provider = Provider::capped(9);
    provider.hint = Some(100);
    provider.once = AtomicBool::new(true);
    let provider = Arc::new(provider);
    let began = Instant::now();
    let (batch, _) = paced(
        &provider,
        reqs(1),
        &mut pace(1),
        tokio::time::sleep(Duration::from_secs(5)),
    )
    .await;
    assert!(matches!(batch, Batch::Stopped(ref s) if s.iter().all(Option::is_none)));
    assert!(began.elapsed() < Duration::from_secs(6));
}

#[tokio::test(start_paused = true)]
async fn the_ceiling_holds_over_every_model_together() {
    let provider = Arc::new(Provider::models(&[("a", 99), ("b", 99)]));
    let requests = (0..3)
        .map(|i| req(format!("a{i}"), Some("a")))
        .chain((0..3).map(|i| req(format!("b{i}"), Some("b"))))
        .collect();
    let (batch, _) = paced(&provider, requests, &mut pace(2), std::future::pending()).await;
    assert!(complete(batch).iter().all(Result::is_ok));
    assert_eq!(provider.peak_all.load(Ordering::SeqCst), 2);
}

#[tokio::test(start_paused = true)]
async fn a_hold_that_ends_between_the_starts_and_the_wake_still_wakes_the_batch() {
    let mut pace = pace(1);
    let now = Instant::now();
    let hold = Duration::from_secs(5);
    let refusal = Refusal {
        said: "429".into(),
        hint: Some(hold),
    };
    pace.refused("", 0, 1, &refusal, now);
    let (tx, _rx) = mpsc::unbounded_channel();
    let mut s = Sched::new(Arc::new(Provider::capped(9)), reqs(1), &mut pace, tx);
    s.fill(now);
    assert_eq!(s.total, 0, "held: nothing starts");
    // The clock moves past the hold before the wake is set: it is still set, from the same `now`.
    tokio::time::advance(hold * 2).await;
    assert_eq!(s.wake(now), Some(now + hold));
}

/// A provider whose requests end as `script` says, no wait asked of a refusal.
fn scripted(script: &[&'static str]) -> Arc<Provider> {
    let mut provider = Provider::capped(99);
    provider.hint = Some(0);
    provider.work = Duration::from_secs(1);
    provider.script = std::sync::Mutex::new(script.iter().copied().collect());
    Arc::new(provider)
}

#[tokio::test(start_paused = true)]
async fn an_ordinary_failure_does_not_widen_the_lane() {
    let provider = scripted(&["fail", "fail", "fail", "fail"]);
    let mut pace =
        Pace::resumed(NonZeroUsize::new(4).unwrap(), [(String::new(), 1)]).jittered(none);
    let (batch, events) = paced(&provider, reqs(4), &mut pace, std::future::pending()).await;
    assert!(complete(batch).iter().all(Result::is_err));
    assert_eq!(pace.width(""), 1);
    assert!(moves(&events).is_empty(), "{:?}", moves(&events));
}

#[tokio::test(start_paused = true)]
async fn an_ordinary_failure_does_not_end_the_refusals_in_a_row() {
    let n = usize::try_from(crate::pace::GIVE_UP_REFUSALS).unwrap();
    let mut script = vec!["refuse"; n - 1];
    script.extend(["fail", "refuse"]);
    let provider = scripted(&script);
    let (batch, _) = paced(&provider, reqs(2), &mut pace(1), std::future::pending()).await;
    let out = complete(batch);
    assert!(matches!(out[0], Err(AgentError::Quit { .. })), "{out:?}");
    assert!(matches!(out[1], Err(AgentError::RateRefused(_))), "{out:?}");
}
