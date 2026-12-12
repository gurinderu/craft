use craft_step::ledger::{Attempt, Line, Outcome, Settled, Tokens, append};
use craft_store::read::Skipped;
use serde_json::json;

use super::of;

fn attempt(tokens: Option<[u64; 4]>, usd: Option<f64>) -> Line {
    Line::Attempt(Attempt {
        id: "t".into(),
        label: "t".into(),
        backend: "opencode".into(),
        tier: "opus".into(),
        model: None,
        models: vec![],
        tokens: tokens.map(|[cache_read, cache_write, input, output]| Tokens {
            input,
            output,
            cache_read,
            cache_write,
            total: input + output + cache_read + cache_write,
        }),
        cost_usd: usd,
        got: "answered".into(),
        at_ms: None,
    })
}

fn settled() -> Line {
    settled_as("t")
}

fn settled_as(id: &str) -> Line {
    Line::Settled(Settled {
        id: id.into(),
        label: id.into(),
        task: json!({"kind": "lens"}),
        tier: "opus".into(),
        outcome: Outcome::Answered,
        retries: 0,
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
    let (s, _) = read(&[settled()]);
    assert_eq!(s, None);
    let d = tempfile::tempdir().unwrap();
    assert_eq!(of(d.path(), &mut Skipped::default()), None);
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
