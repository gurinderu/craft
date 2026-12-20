use craft_step::ledger::{Attempt, Launched, Line, Outcome, Settled, Tokens, append};
use craft_store::read::Skipped;
use serde_json::json;

use super::of;

fn attempt(tokens: Option<[u64; 4]>, usd: Option<f64>) -> Line {
    attempt_got(tokens, usd, "answered")
}

fn attempt_got(tokens: Option<[u64; 4]>, usd: Option<f64>, got: &str) -> Line {
    attempt_with(None, tokens, usd, got)
}

fn attempt_with(
    attempt_id: Option<&str>,
    tokens: Option<[u64; 4]>,
    usd: Option<f64>,
    got: &str,
) -> Line {
    Line::Attempt(Attempt {
        attempt_id: attempt_id.map(str::to_owned),
        id: "t".into(),
        label: "t".into(),
        backend: "opencode".into(),
        tier: "opus".into(),
        model: None,
        host_version: None,
        default_model: None,
        agent: None,
        body: None,
        models: vec![],
        tokens: tokens.map(|[cache_read, cache_write, input, output]| Tokens {
            input,
            output,
            cache_read,
            cache_write,
            total: input + output + cache_read + cache_write,
        }),
        cost_usd: usd,
        got: got.into(),
        at_ms: None,
    })
}

fn launched(attempt_id: &str) -> Line {
    Line::Launched(Launched {
        attempt_id: attempt_id.into(),
        id: "t".into(),
        label: "t".into(),
        backend: "opencode".into(),
        tier: "opus".into(),
        model: None,
        at_ms: None,
    })
}

fn settled() -> Line {
    settled_as("t")
}

fn settled_as(id: &str) -> Line {
    retried(id, 0)
}

fn retried(id: &str, retries: u32) -> Line {
    settled_with(id, retries, Outcome::Answered)
}

fn settled_with(id: &str, retries: u32, outcome: Outcome) -> Line {
    Line::Settled(Settled {
        id: id.into(),
        label: id.into(),
        task: json!({"kind": "lens"}),
        tier: "opus".into(),
        outcome,
        retries,
        prompt_bytes: 1,
        size: None,
        findings: None,
        at_ms: None,
    })
}

fn read(lines: &[Line]) -> (Option<craft_store::retro::ledger::Spent>, Skipped) {
    let d = tempfile::tempdir().unwrap();
    append(d.path(), lines).unwrap();
    let mut skipped = Skipped::default();
    (of(d.path(), &mut skipped), skipped)
}

#[test]
fn every_attempt_s_tokens_and_dollars_are_summed_by_part() {
    let (s, skipped) = read(&[
        attempt(Some([1, 2, 3, 4]), Some(0.5)),
        settled(),
        attempt(Some([10, 20, 30, 40]), Some(1.0)),
    ]);
    assert!(skipped.records.is_empty(), "{:?}", skipped.records);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown), (2, 0));
    assert_eq!(s.parts, [11.0, 22.0, 33.0, 44.0]);
    assert_eq!(s.usd, Some(1.5));
}

#[test]
fn an_attempt_its_host_said_no_tokens_of_is_unknown_and_its_dollars_too() {
    let (s, _) = read(&[
        attempt(Some([1, 2, 3, 4]), Some(0.5)),
        attempt(None, Some(0.0)),
    ]);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown), (2, 1));
    assert_eq!(s.parts, [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(s.usd, None);
}

#[test]
fn one_attempt_without_dollars_leaves_the_run_s_dollars_unknown() {
    let (s, _) = read(&[
        attempt(Some([1, 2, 3, 4]), Some(0.5)),
        attempt(Some([1, 2, 3, 4]), None),
    ]);
    let s = s.unwrap();
    assert_eq!((s.unknown, s.usd), (0, None));
}

#[test]
fn no_dollars_on_tokens_spent_is_no_price_not_a_free_run() {
    let (s, _) = read(&[attempt(Some([1, 0, 0, 0]), Some(0.0))]);
    assert_eq!(s.unwrap().usd, None);
    let (s, _) = read(&[attempt(Some([0, 0, 0, 0]), Some(0.0))]);
    assert_eq!(s.unwrap().usd, Some(0.0), "nothing spent costs nothing");
}

#[test]
fn a_ledger_with_no_attempt_or_no_ledger_prices_nothing() {
    let (s, skipped) = read(&[settled()]);
    assert_eq!(s, None);
    assert!(skipped.records.is_empty(), "{:?}", skipped.records);
    let d = tempfile::tempdir().unwrap();
    let mut skipped = Skipped::default();
    assert_eq!(of(d.path(), &mut skipped), None);
    assert!(
        skipped.records.is_empty(),
        "no ledger is nothing to say: {:?}",
        skipped.records
    );
}

#[test]
fn a_ledger_that_exists_but_does_not_read_prices_nothing_and_is_said() {
    let d = tempfile::tempdir().unwrap();
    let file = craft_step::ledger::file(d.path());
    std::fs::write(&file, b"\xff\xfe not utf-8\n").unwrap();
    let mut skipped = Skipped::default();
    assert_eq!(of(d.path(), &mut skipped), None);
    assert_eq!(skipped.records.len(), 1, "{:?}", skipped.records);
    assert_eq!(skipped.records[0].0, file.display().to_string());
}

#[test]
fn a_line_that_does_not_read_is_an_unknown_spend_and_is_said() {
    let d = tempfile::tempdir().unwrap();
    append(d.path(), &[attempt(Some([1, 2, 3, 4]), Some(0.5))]).unwrap();
    let file = craft_step::ledger::file(d.path());
    let mut text = std::fs::read_to_string(&file).unwrap();
    text.push_str("{not json\n");
    std::fs::write(&file, text).unwrap();
    let mut skipped = Skipped::default();
    let s = of(d.path(), &mut skipped).unwrap();
    assert_eq!((s.attempts, s.unknown, s.usd), (1, 1, None));
    assert_eq!(skipped.records.len(), 1, "{:?}", skipped.records);
}

#[test]
fn a_task_settled_with_no_attempt_beside_attempts_is_an_unknown_spend() {
    let (s, _) = read(&[
        attempt(Some([1, 2, 3, 4]), Some(0.5)),
        settled(),
        settled_as("lost"),
    ]);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown, s.usd), (1, 1, None));
}

/// An attempt of task "t" its host refused for its request rate, asked again.
fn refused_attempt() -> Line {
    attempt_got(Some([1, 0, 0, 0]), Some(0.1), "refused")
}

#[test]
fn a_retried_task_with_fewer_attempts_than_it_was_asked_is_an_unknown_spend() {
    let (s, _) = read(&[attempt(Some([1, 2, 3, 4]), Some(0.5)), retried("t", 1)]);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown, s.usd), (1, 1, None));
}

#[test]
fn a_rate_refusal_is_no_answer_the_task_was_asked_for() {
    let (s, _) = read(&[
        refused_attempt(),
        attempt(Some([1, 2, 3, 4]), Some(0.5)),
        retried("t", 1),
    ]);
    assert_eq!(s.unwrap().unknown, 1);
    let (s, _) = read(&[
        refused_attempt(),
        attempt(Some([1, 2, 3, 4]), Some(0.5)),
        attempt(Some([1, 2, 3, 4]), Some(0.5)),
        retried("t", 1),
    ]);
    assert_eq!(s.unwrap().unknown, 0);
}

/// A task that failed after its retries, put back to pending by a stop and settled again by the
/// resume: each settling counts its own asks, so the first life's lost attempts stay unknown.
#[test]
fn a_task_settled_twice_expects_the_asks_of_both_lives() {
    let life = || attempt(Some([1, 2, 3, 4]), Some(0.5));
    let died = settled_with("t", 2, Outcome::Died);
    let resumed = settled_with("t", 2, Outcome::Retried);
    let (s, _) = read(&[died, life(), life(), life(), resumed]);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown, s.usd), (3, 3, None));
}

/// A task settled twice with an attempt line for every ask of both lives is fully known: its
/// tokens and its host's dollars of both lives stand.
#[test]
fn a_task_settled_twice_with_every_attempt_keeps_its_dollars() {
    let life = || attempt(Some([1, 2, 3, 4]), Some(0.5));
    let (s, _) = read(&[
        life(),
        settled_with("t", 0, Outcome::Died),
        life(),
        settled(),
    ]);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown, s.usd), (2, 0, Some(1.0)));
    assert_eq!(s.parts, [2.0, 4.0, 6.0, 8.0]);
}

#[test]
fn matched_launches_keep_exact_known_spend_including_normal_retries() {
    let (s, skipped) = read(&[
        launched("a1"),
        attempt_with(Some("a1"), Some([1, 2, 3, 4]), Some(0.25), "unanswered"),
        launched("a2"),
        attempt_with(Some("a2"), Some([10, 20, 30, 40]), Some(0.75), "answered"),
        retried("t", 1),
    ]);
    assert!(skipped.records.is_empty(), "{:?}", skipped.records);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown, s.usd), (2, 0, Some(1.0)));
    assert_eq!(s.parts, [11.0, 22.0, 33.0, 44.0]);
    assert_eq!(s.problem(), None);
}

#[test]
fn an_unmatched_launch_with_a_recovered_answer_marks_spend_unknown() {
    let (s, _) = read(&[launched("a1"), settled()]);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown, s.usd), (1, 1, None));
    assert_eq!(
        s.problem(),
        Some(craft_store::cost::problem::Problem::Partial)
    );
}

#[test]
fn an_unmatched_launch_before_a_priced_retry_marks_total_spend_unknown() {
    let (s, _) = read(&[
        launched("a1"),
        launched("a2"),
        attempt_with(Some("a2"), Some([10, 20, 30, 40]), Some(0.75), "answered"),
        settled(),
    ]);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown, s.usd), (2, 1, None));
    assert_eq!(s.parts, [10.0, 20.0, 30.0, 40.0]);
    assert_eq!(
        s.problem(),
        Some(craft_store::cost::problem::Problem::Partial)
    );
}

#[test]
fn an_unmatched_launch_alone_marks_an_unsettled_run_unknown() {
    let (s, _) = read(&[launched("a1")]);
    let s = s.unwrap();
    assert_eq!((s.attempts, s.unknown, s.usd), (1, 1, None));
    assert_eq!(
        s.problem(),
        Some(craft_store::cost::problem::Problem::Partial)
    );
}
