//! The runner under a pace, against a stand-in provider that refuses for its request rate (realm
//! @nick/craft, node #889). Tokio's clock is paused: a wait costs no real time.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::*;
use crate::Usage;
use crate::pace::BACKOFF_BASE;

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
    /// The labels refused every time, whatever is in flight.
    refused: Vec<&'static str>,
    active: std::sync::Mutex<HashMap<String, usize>>,
    peak: AtomicUsize,
    /// The most requests in flight at once, over every model.
    peak_all: AtomicUsize,
    /// Each request's label and when it was asked, in the order asked.
    asked: std::sync::Mutex<Vec<(String, Instant)>>,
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
            refused: Vec::new(),
            active: std::sync::Mutex::default(),
            peak: AtomicUsize::new(0),
            peak_all: AtomicUsize::new(0),
            busy: AtomicUsize::new(0),
            asked: std::sync::Mutex::default(),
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
        self.asked
            .lock()
            .unwrap()
            .push((request.label.clone(), Instant::now()));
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
        let refuse = scripted.map_or(now > cap, |s| s == "refuse")
            || self.refused.contains(&request.label.as_str());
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

fn reqs_named(labels: &[&str]) -> Vec<AgentRequest> {
    labels.iter().map(|l| req((*l).to_owned(), None)).collect()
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
    // Settled at the provider's own width.
    assert_eq!(pace.width(""), 4);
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
    // Of the rest, those refused past their free asks are failures that spent an attempt; those
    // queued when the pace gave up never started again.
    let count =
        |f: fn(&Result<AgentReply, AgentError>) -> bool| out.iter().filter(|o| f(o)).count();
    let spent = count(|o| matches!(o, Err(AgentError::Quit { .. })));
    let not_started = count(|o| matches!(o, Err(AgentError::NotStarted)));
    assert_eq!((spent, not_started), (2, 3), "{out:?}");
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
async fn a_request_of_another_model_starts_past_a_held_one_queued_before_it() {
    // Four slow requests fill the ceiling; three are refused and held, queued again ahead of the
    // fast one, which must start as soon as there is room, not when the slow lane's hold ends.
    let provider = Arc::new(Provider::models(&[("slow", 1), ("fast", 99)]));
    let requests = (0..4)
        .map(|i| req(format!("s{i}"), Some("slow")))
        .chain([req("f0".into(), Some("fast"))])
        .collect();
    let began = Instant::now();
    let (batch, _) = paced(&provider, requests, &mut pace(4), std::future::pending()).await;
    assert!(complete(batch).iter().all(Result::is_ok));
    let asked = provider.asked.lock().unwrap().clone();
    let fast = asked
        .iter()
        .find(|(l, _)| l == "f0")
        .map(|(_, at)| *at - began);
    // The slow lane is held for its first backoff, a second unjittered.
    assert!(
        fast.is_some_and(|at| at < BACKOFF_BASE / 2),
        "{fast:?} {asked:?}"
    );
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

thread_local! {
    /// How many times [`ticking`] was read on this thread.
    static TICKS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// A clock a millisecond later at each reading than the last: two readings in one pass of the
/// loop differ, as they can on a real clock.
fn ticking() -> Instant {
    let n = TICKS.with(|t| {
        let n = t.get() + 1;
        t.set(n);
        n
    });
    Instant::now() + Duration::from_millis(n)
}

#[tokio::test(start_paused = true)]
async fn a_hold_that_ends_between_the_starts_and_the_wake_still_wakes_the_batch() {
    // The one request is refused once and held 1.5 ms (half the 3 ms backoff, unjittered): the
    // loop's next pass reads the clock 1 ms after the refusal — held, nothing starts — and a
    // second reading for the wake would come 2 ms after it, past the hold, setting no wake with
    // nothing in flight: the batch would never move again.
    let mut provider = Provider::capped(9);
    provider.once = AtomicBool::new(true);
    provider.work = Duration::from_secs(1);
    let provider = Arc::new(provider);
    let mut pace = pace(1)
        .backing_off(Duration::from_millis(3))
        .clocked(ticking);
    let ran = tokio::time::timeout(
        Duration::from_secs(60),
        paced(&provider, reqs(1), &mut pace, std::future::pending()),
    )
    .await;
    let (batch, events) = ran.expect("the batch never woke after its hold");
    assert!(complete(batch).iter().all(Result::is_ok));
    let wait = events.iter().find_map(|e| match e {
        RunEvent::Paced { wait, .. } => *wait,
        RunEvent::Started { .. } | RunEvent::Finished { .. } | RunEvent::Failed { .. } => None,
    });
    assert_eq!(wait, Some(Duration::from_micros(1500)));
}

#[tokio::test(start_paused = true)]
async fn a_give_up_keeps_the_answers_of_another_model_s_runs_still_in_flight() {
    let mut provider = Provider::models(&[("refused", 0), ("busy", 99)]);
    provider.work = Duration::from_secs(3600);
    let provider = Arc::new(provider);
    let requests = vec![
        req("busy".into(), Some("busy")),
        req("refused".into(), Some("refused")),
        req("again".into(), Some("refused")),
        req("waiting".into(), Some("refused")),
    ];
    let mut pace = pace(4);
    let (batch, _) = paced(&provider, requests, &mut pace, std::future::pending()).await;
    let out = complete(batch);
    // The pace gave up long before the busy run's hour was out: that run still answered.
    assert!(
        matches!(&out[0], Ok(r) if r.text.as_deref() == Some("busy")),
        "{out:?}"
    );
    // Of the refused model's three, the one asked when the pace gave up carries the cause; the
    // rest spent their attempts or never started again.
    let gave_up = out[1..]
        .iter()
        .filter(|o| matches!(o, Err(AgentError::RateRefused(_))))
        .count();
    let answered = out[1..].iter().filter(|o| o.is_ok()).count();
    assert_eq!((gave_up, answered), (1, 0), "{out:?}");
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
    // The first request is refused within its three free asks and once past them (that refusal
    // its failure, counted all the same), the second three times and then fails; the third's
    // refusal is the eighth counted at one.
    let mut script = vec!["refuse"; 7];
    script.extend(["fail", "refuse"]);
    let provider = scripted(&script);
    let (batch, _) = paced(&provider, reqs(3), &mut pace(1), std::future::pending()).await;
    let out = complete(batch);
    assert!(
        matches!(&out[0], Err(AgentError::Quit { stderr, .. }) if stderr.contains("429")),
        "{out:?}"
    );
    assert!(
        matches!(&out[1], Err(AgentError::Quit { stderr, .. }) if stderr == "boom"),
        "{out:?}"
    );
    assert!(matches!(out[2], Err(AgentError::RateRefused(_))), "{out:?}");
}

#[tokio::test(start_paused = true)]
async fn a_request_refused_every_time_fails_past_its_free_asks_and_the_others_go_on() {
    let mut provider = Provider::capped(99);
    provider.refused = vec!["bad"];
    provider.hint = Some(0);
    provider.work = Duration::from_secs(1);
    let provider = Arc::new(provider);
    // The refused request is fourth here and second in the next batch: its free asks are its
    // own, whatever place it holds.
    let mut requests = reqs(6);
    requests.insert(3, req("bad".into(), None));
    let mut pace = pace(4);
    let (batch, _) = paced(&provider, requests, &mut pace, std::future::pending()).await;
    let out = complete(batch);
    // The refused request ends as a failure that spent its attempt, never the batch's stop.
    assert!(
        matches!(&out[3], Err(AgentError::Quit { stderr, .. }) if stderr.contains("429")),
        "{out:?}"
    );
    let others = out.iter().enumerate().filter(|(i, _)| *i != 3);
    assert!(others.clone().all(|(_, o)| o.is_ok()), "{out:?}");
    let asked = |label: &str| {
        provider
            .asked
            .lock()
            .unwrap()
            .iter()
            .filter(|(l, _)| l == label)
            .count()
    };
    let free = usize::try_from(crate::pace::FREE_ASKS_AGAIN).unwrap();
    assert_eq!(asked("bad"), free + 1);
    // Its next attempt, in the run's next batch, has no free ask left.
    let (batch, _) = paced(
        &provider,
        vec![req("good".into(), None), req("bad".into(), None)],
        &mut pace,
        std::future::pending(),
    )
    .await;
    let out = complete(batch);
    assert!(matches!(&out[1], Err(AgentError::Quit { .. })), "{out:?}");
    assert_eq!(asked("bad"), free + 2);
}

#[tokio::test(start_paused = true)]
async fn throttling_from_any_width_down_to_the_provider_s_spends_no_attempt() {
    // The provider takes one at a time; the lane halves down to it from each ceiling, and every
    // refusal on the way is the batch's own rate: each request still answers.
    for ceiling in [1, 4, 16] {
        let provider = Arc::new(Provider::capped(1));
        let (batch, _) = paced(
            &provider,
            reqs(40),
            &mut pace(ceiling),
            std::future::pending(),
        )
        .await;
        let out = complete(batch);
        let failed = out.iter().filter(|o| o.is_err()).count();
        assert_eq!(failed, 0, "ceiling {ceiling}: {out:?}");
    }
}

/// A provider refusing `refused` whatever comes, no wait asked, and taking the rest.
fn refusing(refused: Vec<&'static str>) -> Arc<Provider> {
    let mut provider = Provider::capped(99);
    provider.refused = refused;
    provider.hint = Some(0);
    Arc::new(provider)
}

/// When `provider` was asked `label`'s requests, in order.
fn asked_at(provider: &Provider, label: &str) -> Vec<Instant> {
    let asked = provider.asked.lock().unwrap();
    asked
        .iter()
        .filter(|(l, _)| l == label)
        .map(|(_, at)| *at)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn a_refusal_past_free_asks_still_holds_the_lane_before_the_next_start() {
    let provider = refusing(vec!["bad"]);
    let mut pace = pace(1);
    let (batch, _) = paced(
        &provider,
        reqs_named(&["bad"]),
        &mut pace,
        std::future::pending(),
    )
    .await;
    assert!(matches!(&complete(batch)[0], Err(AgentError::Quit { .. })));
    // Its next attempt, in the run's next batch, waits out the backoff of that last refusal: the
    // fourth in a row, a wait of eight seconds unjittered.
    let (batch, _) = paced(
        &provider,
        reqs_named(&["bad"]),
        &mut pace,
        std::future::pending(),
    )
    .await;
    assert!(matches!(&complete(batch)[0], Err(AgentError::Quit { .. })));
    let at = asked_at(&provider, "bad");
    let free = usize::try_from(crate::pace::FREE_ASKS_AGAIN).unwrap();
    assert_eq!(at.len(), free + 2);
    let gap = at[free + 1] - at[free];
    assert!(gap >= Duration::from_secs(8), "{gap:?}");
}

#[tokio::test(start_paused = true)]
async fn one_request_refused_for_itself_alone_at_the_tail_fails_in_every_attempt() {
    // Three attempts, each a batch of the run: three free refusals and one past them, then one
    // per later attempt — six counted, short of the bound.
    let provider = refusing(vec!["bad"]);
    let mut pace = pace(1);
    for attempt in 1..=3 {
        let (batch, _) = paced(
            &provider,
            reqs_named(&["bad"]),
            &mut pace,
            std::future::pending(),
        )
        .await;
        let out = complete(batch);
        assert!(
            matches!(&out[0], Err(AgentError::Quit { stderr, .. }) if stderr.contains("429")),
            "attempt {attempt}: {out:?}"
        );
    }
}

#[tokio::test(start_paused = true)]
async fn two_requests_refused_for_everything_at_the_tail_stop_the_run_for_the_rate() {
    // Four refusals of each — three free and one past them — are the eight in a row of the bound.
    let provider = refusing(vec!["bad", "worse"]);
    let (batch, _) = paced(
        &provider,
        reqs_named(&["bad", "worse"]),
        &mut pace(1),
        std::future::pending(),
    )
    .await;
    let out = complete(batch);
    assert!(
        matches!(&out[0], Err(AgentError::Quit { stderr, .. }) if stderr.contains("429")),
        "{out:?}"
    );
    assert!(
        matches!(&out[1], Err(AgentError::RateRefused(said)) if said.contains("429")),
        "{out:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn a_refusal_past_free_asks_with_others_in_flight_fails_it_alone() {
    // The refused request's model is its own; the others, each an hour's work, are still in
    // flight when it fails past its free asks: they answer, and nothing stops.
    let mut provider = Provider::models(&[("busy", 99)]);
    provider.refused = vec!["bad"];
    provider.hint = Some(0);
    provider.work = Duration::from_secs(3600);
    let provider = Arc::new(provider);
    let mut requests: Vec<AgentRequest> =
        (0..3).map(|i| req(format!("b{i}"), Some("busy"))).collect();
    requests.push(req("bad".into(), Some("refused")));
    let (batch, _) = paced(&provider, requests, &mut pace(4), std::future::pending()).await;
    let out = complete(batch);
    assert!(out[..3].iter().all(Result::is_ok), "{out:?}");
    assert!(
        matches!(&out[3], Err(AgentError::Quit { stderr, .. }) if stderr.contains("429")),
        "{out:?}"
    );
    let at = asked_at(&provider, "bad");
    let busy_done = asked_at(&provider, "b0")[0] + Duration::from_secs(3600);
    assert!(at.iter().all(|t| *t < busy_done), "{at:?}");
}

#[tokio::test(start_paused = true)]
async fn three_requests_refused_whatever_comes_stop_the_run_within_their_free_asks() {
    let mut provider = Provider::capped(99);
    provider.refused = vec!["a", "b", "c"];
    provider.hint = Some(0);
    let provider = Arc::new(provider);
    let requests = ["a", "b", "c"].map(|l| req(l.into(), None)).to_vec();
    let (batch, _) = paced(&provider, requests, &mut pace(1), std::future::pending()).await;
    let out = complete(batch);
    let gave_up = out
        .iter()
        .filter(|o| matches!(o, Err(AgentError::RateRefused(_))))
        .count();
    assert_eq!(gave_up, 1, "{out:?}");
}
