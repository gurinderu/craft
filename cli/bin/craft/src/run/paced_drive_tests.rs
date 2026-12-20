//! The loop's pace against a provider that refuses for its request rate (realm @nick/craft, node
//! #889): the stand-in host refuses a RATE task while as many RATE tasks as `cap` are answering
//! (counted under a lock), and a RATE-ALWAYS task always, each in Codex's own error line. Whether
//! a third is in flight beside the two it took is not left to how fast the host starts processes:
//! a RATE task it took holds its answer until another is refused after it was taken, the lane's
//! width the drive last said (`width`) is at or under `cap`, every RATE task of the `total` is
//! answered or taken, or `RATE_HOLD` has passed by the clock — so no hold waits on a start the
//! drive is not bound to make. A hold that ends on the clock answers all the same, and says the
//! state it ended in (`waited-out`); the round asks that at least one hold waited and then ended on
//! a refusal or the lane's width (`holds`), a refusal its first look already found not counted.
//! No test sleeps on a wait: the bench's first backoff is a millisecond (`Bench::backoff`).

use super::*;
use crate::run::paced;

fn rated(n: usize) -> Vec<Spec> {
    let ids = ["a", "b", "c", "d", "e", "f", "g", "h"];
    ids.iter()
        .take(n)
        .map(|id| Spec(id, "RATE", None))
        .collect()
}

fn numbers(bench: &Bench, file: &str) -> Vec<usize> {
    std::fs::read_to_string(bench.path(file))
        .unwrap_or_default()
        .split_whitespace()
        .map(|n| n.parse().unwrap())
        .collect()
}

#[tokio::test]
async fn a_round_settles_under_the_providers_width_and_a_refusal_spends_no_attempt() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 4;
    std::fs::write(bench.path("log/cap"), "2").unwrap();
    std::fs::write(bench.path("log/total"), "8").unwrap();
    std::fs::write(bench.path("log/width"), "4").unwrap();
    let fake = bench.fake(rated(8));
    let answer = bench.drive(&fake).await;
    // Each hold the stand-in gave up on, with the state it gave up in.
    let waited = std::fs::read_to_string(bench.path("log/waited-out")).unwrap_or_default();
    assert!(answer.finished, "{}\nwaited out: {waited}", answer.text);
    // Every task answered in the round it was handed out in: no refusal reached the binary.
    let submits = fake.submits.borrow();
    assert_eq!(submits.len(), 1, "{submits:?}\nwaited out: {waited}");
    assert_eq!(
        (submits[0].agents, submits[0].limit.as_deref()),
        (8, None),
        "waited out: {waited}"
    );
    for id in ["a", "h"] {
        assert_eq!(bench.answer(id), json!({"answer": "ok"}));
    }
    // A hold may run out on the clock — the drive is not bound to start what would end it — but
    // not every one: the refusal path the round is about ended at least one.
    let holds = std::fs::read_to_string(bench.path("log/holds")).unwrap_or_default();
    assert!(
        holds.lines().any(|h| h == "refusal" || h == "width"),
        "no hold ended on a refusal or the lane's width, each ran out its {RATE_HOLD:?}: {holds:?}\nwaited out: {waited}"
    );
    // Of the first four, the provider took two and refused two: the first refusal, with all four
    // in flight, halves the lane to exactly the provider's width.
    let lines = bench.lines.borrow();
    let first = lines.iter().find(|l| l.starts_with('⏬'));
    let said = "⏬ big: the provider refused for its request rate (ERROR: exceeded retry limit, last status: 429 Too Many Requests; retry after 0 s) — 2 task(s) at once now, was 4;";
    assert!(first.is_some_and(|l| l.starts_with(said)), "{lines:#?}");
    // Every try past the eight answers was a refusal, and the lane kept for the resume is at or
    // under the provider's width, below the ceiling.
    assert!(numbers(&bench, "log/tries").len() > 8);
    let kept: Value =
        serde_json::from_str(&std::fs::read_to_string(paced::file(&bench.path("run"))).unwrap())
            .unwrap();
    let width = kept["widths"]["big"].as_u64().unwrap();
    assert!((1..=2).contains(&width), "{kept} {lines:#?}");
    // The stream says each refused attempt as a failure, then its task's next start.
    let events = bench.events.borrow();
    assert!(events.iter().any(|e| matches!(e, Event::TaskFailed { reason, .. } if reason.starts_with("refused for its request rate, asked again"))));
    // Each process the host ran is in the run's task ledger: one per try, the refused ones as
    // `refused` before their task's answer (realm @nick/craft, node #892).
    let ledger = craft_step::ledger::read(&bench.path("run")).unwrap();
    let got: Vec<String> = ledger
        .lines
        .iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => Some(a.got.clone()),
            craft_step::ledger::Line::Launched(_)
            | craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_) => None,
        })
        .collect();
    let tries = numbers(&bench, "log/tries").len();
    assert_eq!(got.len(), tries, "{got:?}");
    assert_eq!(got.iter().filter(|g| *g == "answered").count(), 8);
    assert_eq!(got.iter().filter(|g| *g == "refused").count(), tries - 8);
}

#[tokio::test]
async fn a_refusal_that_keeps_coming_at_one_stops_the_run_with_its_cause() {
    // Every task refused, each past its free asks: the model's refusals at one reach the pace's
    // bound and the run stops on them.
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 2;
    let fake = bench.fake(vec![
        Spec("a", "RATE-ALWAYS", None),
        Spec("b", "RATE-ALWAYS", None),
        Spec("c", "RATE-ALWAYS", None),
        Spec("d", "do d", None),
    ]);
    // The stand-in binary stops on the limit; the real one's stop is tests/run_paced.rs's.
    bench.drive(&fake).await;
    let submits = fake.submits.borrow();
    assert_eq!(submits.len(), 1, "{submits:?}");
    let limit = submits[0].limit.clone().unwrap_or_default();
    assert_eq!(
        limit,
        "the provider kept refusing for its request rate: ERROR: exceeded retry limit, last status: 429 Too Many Requests; retry after 0 s"
    );
    // Nothing more started once it gave up: the plain task, queued last, never ran.
    assert_eq!(
        bench.calls().iter().filter(|c| c.contains("do d")).count(),
        0
    );
    assert!(
        bench
            .events
            .borrow()
            .iter()
            .any(|e| matches!(e, Event::UsageLimit { text } if *text == limit))
    );
}

#[tokio::test]
async fn a_task_refused_every_time_fails_past_its_free_asks_and_the_run_goes_on() {
    // One task the provider refuses whatever is in flight, beside tasks it takes: in each round it
    // is asked again at no attempt within its free asks, then fails as any task does. Only the
    // refusals within free asks count toward giving up, three a round, and the counts are each
    // round's own: the run is never stopped on it.
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 2;
    let fake = bench.fake(vec![
        Spec("a", "RATE-ALWAYS", None),
        Spec("b", "do b", None),
        Spec("c", "do c", None),
    ]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let submits = fake.submits.borrow();
    // Handed out three times by the stand-in binary, as an unanswered task is: no limit said.
    assert_eq!(submits.len(), 3, "{submits:?}");
    assert!(submits.iter().all(|s| s.limit.is_none()), "{submits:?}");
    for id in ["b", "c"] {
        assert_eq!(bench.answer(id), json!({"answer": "ok"}));
    }
    // Its free asks and the refusal past them, in each of its three rounds.
    let free = usize::try_from(craft_agent::pace::FREE_ASKS_AGAIN).unwrap();
    assert_eq!(numbers(&bench, "log/tries").len(), 3 * (free + 1));
}

#[tokio::test]
async fn a_resumed_run_starts_at_the_width_it_kept() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 4;
    std::fs::write(paced::file(&bench.path("run")), r#"{"widths":{"big":1}}"#).unwrap();
    let fake = bench.fake(vec![
        Spec("a", "do a", None),
        Spec("b", "do b", None),
        Spec("c", "do c", None),
        Spec("d", "do d", None),
    ]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let alive = numbers(&bench, "log/alive");
    assert_eq!(alive.first(), Some(&1), "{alive:?}");
    assert!(alive.iter().all(|n| *n <= 2), "{alive:?}");
    assert!(
        bench
            .lines
            .borrow()
            .iter()
            .any(|l| l == "⏫ big: 2 task(s) at once now, was 1")
    );
}

#[tokio::test]
async fn a_run_that_kept_no_width_starts_at_its_concurrency_and_keeps_none() {
    let mut bench = Bench::new(HostKind::Codex);
    bench.concurrency = 3;
    // Each task holds its answer until one has seen all three in flight, so the peak does not
    // hang on the three starting within one answer's time.
    std::fs::write(bench.path("log/gather"), "3").unwrap();
    let fake = bench.fake(vec![
        Spec("a", "do a GATHER", None),
        Spec("b", "do b GATHER", None),
        Spec("c", "do c GATHER", None),
    ]);
    assert!(bench.drive(&fake).await.finished);
    assert_eq!(numbers(&bench, "log/alive").iter().max(), Some(&3));
    assert!(!paced::file(&bench.path("run")).exists());
}

/// The attempts of the run's task ledger, `(got, tokens)` each.
fn attempts(bench: &Bench) -> Vec<(String, Option<craft_step::ledger::Tokens>)> {
    craft_step::ledger::read(&bench.path("run"))
        .unwrap()
        .lines
        .into_iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => Some((a.got, a.tokens)),
            craft_step::ledger::Line::Launched(_)
            | craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_) => None,
        })
        .collect()
}

/// A process refused for the request rate after its host said what it spent keeps that spend in
/// the ledger, as `refused`; so does each of a run the pace gave up on (realm @nick/craft, node
/// #892): a refusal is never a free try in the ledger's sums.
#[tokio::test]
async fn a_rate_refused_process_and_a_run_the_pace_gave_up_on_keep_their_spend() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.concurrency = 2;
    let fake = bench.fake(vec![
        Spec("a", "PER-MINUTE-SPENT", None),
        Spec("b", "PER-MINUTE-SPENT", None),
        Spec("c", "PER-MINUTE-SPENT", None),
    ]);
    bench.drive(&fake).await;
    let limit = fake.submits.borrow()[0].limit.clone().unwrap_or_default();
    assert!(
        limit.starts_with("the provider kept refusing for its request rate"),
        "the pace gave up: {limit}"
    );
    let got = attempts(&bench);
    // Refused while the pace asked again; past a task's free asks, unanswered; the one the pace
    // gave up at, the limit.
    assert!(
        got.iter().filter(|(how, _)| how == "refused").count() >= 3,
        "{got:?}"
    );
    assert_eq!(
        got.iter().filter(|(how, _)| how == "limit").count(),
        1,
        "{got:?}"
    );
    for (_, tokens) in &got {
        let t = tokens
            .as_ref()
            .unwrap_or_else(|| panic!("spend lost: {got:?}"));
        assert_eq!((t.input, t.output, t.total), (5, 2, 7), "{got:?}");
    }
}

/// One RATE task given to the stand-in host as the drive gives it, the log's `cap`, `width` and
/// `total` as named; the host's process, still running.
fn rate_task(bench: &Bench, (cap, width, total): (u32, u32, u32)) -> std::process::Child {
    for (file, n) in [("cap", cap), ("width", width), ("total", total)] {
        std::fs::write(bench.path(&format!("log/{file}")), n.to_string()).unwrap();
    }
    let mut child = std::process::Command::new(bench.path("host"))
        .args(["-o", bench.path("log/out").to_str().unwrap()])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), b"RATE").unwrap();
    child
}

/// A hold nothing ends but the clock: the stand-in answers after `RATE_HOLD` all the same, says
/// it ran out (`clock`) and the state it gave up in.
#[test]
fn the_stand_ins_hold_runs_out_on_the_clock_and_says_its_state() {
    let bench = Bench::new(HostKind::Codex);
    // Taken (none held, cap 1), the width over the cap, a second task never coming.
    let status = rate_task(&bench, (1, 4, 2)).wait().unwrap();
    assert!(status.success(), "{status:?}");
    let holds = std::fs::read_to_string(bench.path("log/holds")).unwrap();
    assert_eq!(holds, "clock\n");
    let waited = std::fs::read_to_string(bench.path("log/waited-out")).unwrap();
    assert_eq!(
        waited,
        "width 4, held 1, answered 0, refused 0 (0 when taken)\n"
    );
    assert_eq!(bench.path("log/answered").read_dir().unwrap().count(), 1);
}

/// A refusal between a task's take and its first look ends its hold at once, said as such — not
/// as a hold that waited for it.
#[test]
fn a_refusal_between_the_take_and_the_first_look_ends_the_hold_at_once() {
    let bench = Bench::new(HostKind::Codex);
    std::fs::write(bench.path("log/pause"), "").unwrap();
    let mut child = rate_task(&bench, (1, 4, 2));
    let paused = bench.path("log/paused");
    let bound = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !paused.exists() {
        assert!(std::time::Instant::now() < bound, "the task never paused");
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    std::fs::write(bench.path("log/refused"), "1\n").unwrap();
    std::fs::write(bench.path("log/go"), "").unwrap();
    assert!(child.wait().unwrap().success());
    let holds = std::fs::read_to_string(bench.path("log/holds")).unwrap();
    assert_eq!(holds, "refusal-at-once\n");
    assert!(!bench.path("log/waited-out").exists());
}
