//! The loop's pace against a provider that refuses for its request rate (realm @nick/craft, node
//! #889): the stand-in host refuses a RATE task while as many RATE tasks as `cap` are answering
//! (counted under a lock), and a RATE-ALWAYS task always, each in Codex's own error line. No test
//! sleeps on a wait: the bench's first backoff is a millisecond (`Bench::backoff`).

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
    let fake = bench.fake(rated(8));
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    // Every task answered in the round it was handed out in: no refusal reached the binary.
    let submits = fake.submits.borrow();
    assert_eq!(submits.len(), 1, "{submits:?}");
    assert_eq!((submits[0].agents, submits[0].limit.as_deref()), (8, None));
    for id in ["a", "h"] {
        assert_eq!(bench.answer(id), json!({"answer": "ok"}));
    }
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
    // One task the provider refuses whatever is in flight, beside tasks it takes: the refused one
    // is asked again for free a bounded number of times, then spends its attempts as any failure
    // does. Each refusal still holds its lane and counts toward the pace's bound, but the tasks
    // the provider takes end the refusals in a row, and alone in the later rounds it makes one
    // refusal per attempt — six in all, short of eight: the run is never stopped on it.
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
    // Its free asks in the first round, then one ask per attempt: none left for the later rounds.
    let free = usize::try_from(craft_agent::pace::FREE_ASKS_AGAIN).unwrap();
    assert_eq!(numbers(&bench, "log/tries").len(), free + 1 + 2);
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
    let fake = bench.fake(vec![
        Spec("a", "do a", None),
        Spec("b", "do b", None),
        Spec("c", "do c", None),
    ]);
    assert!(bench.drive(&fake).await.finished);
    assert_eq!(numbers(&bench, "log/alive").iter().max(), Some(&3));
    assert!(!paced::file(&bench.path("run")).exists());
}
