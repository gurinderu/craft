//! A reduced round — a delta round over the fix commits only, or a light pass — never approves:
//! Approve comes only from a full round; findings still raise its verdict as ever.

use serde_json::{Value, json};

use super::{verdict, verdict_line};
use crate::prompts::ReScope;
use crate::state::{RunState, STATE_VERSION};

/// A finished Rust run with `settled` findings, no gate asked, `light` and `scope` as given.
fn run(settled: &[Value], light: bool, scope: ReScope) -> RunState {
    let mut s: RunState = serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false,
                 "files": ["src/lib.rs"], "stat": "", "log": ""},
        "tracks": [{"profile": "rust", "files": ["src/lib.rs"]}], "uncovered": [], "light": light,
        "phase": "done", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
        "findings": [], "settled": settled, "notes": [], "notRun": []
    }))
    .unwrap();
    s.gate = crate::gate::Gate::not_asked();
    s.context.re_review = scope;
    s
}

fn confirmed(severity: &str) -> Value {
    json!({"severity": severity, "tier": "confirmed", "title": "t", "file": "src/lib.rs"})
}

#[test]
fn a_clean_delta_round_is_a_warning_that_says_why() {
    let s = run(&[], false, ReScope::Fixes);
    let v = verdict(&s);
    assert_eq!(v, "Warning", "a delta round never approves");
    let line = verdict_line(&s, &v);
    assert!(
        line.starts_with("Warning — ") && line.contains("Approve comes only from a full round"),
        "{line}"
    );
}

#[test]
fn a_clean_light_pass_is_a_warning() {
    let s = run(&[], true, ReScope::First);
    let v = verdict(&s);
    assert_eq!(v, "Warning");
    assert!(
        verdict_line(&s, &v).contains("Approve comes only from a full round"),
        "{}",
        verdict_line(&s, &v)
    );
}

#[test]
fn a_full_round_still_approves() {
    for scope in [ReScope::First, ReScope::Rescan] {
        let s = run(&[], false, scope);
        let v = verdict(&s);
        assert_eq!(v, "Approve", "{scope:?}");
        assert_eq!(verdict_line(&s, &v), "Approve", "{scope:?}");
    }
}

#[test]
fn findings_still_raise_a_delta_round_and_its_cap_note_is_absent() {
    let high = run(&[confirmed("High")], false, ReScope::Fixes);
    assert_eq!(verdict(&high), "Block");
    let medium = run(&[confirmed("Medium")], false, ReScope::Fixes);
    let v = verdict(&medium);
    assert_eq!(v, "Warning");
    assert!(
        !verdict_line(&medium, &v).contains("Approve comes only from a full round"),
        "a Warning a finding earned is not a cap"
    );
}

#[test]
fn a_fresh_run_said_to_be_a_delta_is_a_warning() {
    let mut s = run(&[], false, ReScope::First);
    s.delta = true;
    let v = verdict(&s);
    assert_eq!(v, "Warning");
    assert!(
        verdict_line(&s, &v).contains("a delta round"),
        "{}",
        verdict_line(&s, &v)
    );
}

#[test]
fn incomplete_wins_over_the_cap_and_the_line_names_no_cap() {
    let mut s = run(&[], false, ReScope::Fixes);
    s.not_run.push("lens errors: died".into());
    let v = verdict(&s);
    assert_eq!(
        v, "INCOMPLETE",
        "what did not run is the cause, not the cap"
    );
    assert!(
        !verdict_line(&s, &v).contains("never approves"),
        "{}",
        verdict_line(&s, &v)
    );
}

#[test]
fn a_delta_round_over_nothing_reviewable_does_not_approve() {
    let mut s = run(&[], false, ReScope::Fixes);
    let mut docs = s.diff.clone();
    docs.files = vec!["README.md".into()];
    s.exit = crate::coverage::exit(&docs, 0, "Rust", true);
    let v = verdict(&s);
    assert_eq!(v, "Warning");
    let line = verdict_line(&s, &v);
    assert!(
        line.starts_with("Warning — NOTHING NEEDED REVIEWING") && line.contains("never approves"),
        "{line}"
    );
    let mut full = run(&[], false, ReScope::First);
    full.exit = s.exit;
    assert_eq!(verdict(&full), "Approve (nothing to review)");
}

#[test]
fn a_rescan_is_not_capped_even_if_delta_flag_is_set_on_state() {
    let mut s = run(&[], false, ReScope::Rescan);
    s.delta = true;
    let v = verdict(&s);
    assert_eq!(v, "Approve");
    assert_eq!(verdict_line(&s, &v), "Approve");
}

/// A periodic re-read run light though full depth was asked (realm @nick/craft, node #1057): the
/// verdict and the light section name the period and `fullEvery=1`, never an asked `depth=light`.
#[test]
fn a_lowered_round_names_the_period_and_the_way_to_a_full_review() {
    let mut s = run(&[], true, ReScope::Rescan);
    s.chain.lightened = true;
    let mut docs = s.diff.clone();
    docs.files = vec!["README.md".into()];
    s.exit = crate::coverage::exit(&docs, 0, "Rust", true);
    let v = verdict(&s);
    let line = verdict_line(&s, &v);
    let section = super::light::section(&s);
    for text in [&line, &section] {
        assert!(
            text.contains("periodic re-read") && text.contains("`fullEvery=1` at full depth"),
            "{text}"
        );
        assert!(
            !text.contains("depth=light") && !text.contains("depth=full"),
            "{text}"
        );
    }
    assert!(section.contains("ended before any lens ran"), "{section}");
    assert!(
        section.contains("Re-run once the cause above is fixed; for a full review of the whole diff that still judges the chain's open findings, run the next round with `fullEvery=1` at full depth.\n"),
        "{section}"
    );
    // A Warning a finding earned is no cap of the period's, though the line is still marked.
    let mut held = run(&[confirmed("Medium")], true, ReScope::Rescan);
    held.chain.lightened = true;
    let v = verdict(&held);
    assert_eq!(v, "Warning");
    let line = verdict_line(&held, &v);
    assert!(
        line.contains("light pass (the branch's periodic re-read, run light)")
            && !line.contains("never approves"),
        "{line}"
    );
    // No plan with no exit either: no lens ran, whatever ended the run.
    s.exit = None;
    let section = super::light::section(&s);
    assert!(section.contains("ended before any lens ran"), "{section}");
}

/// A run with nothing changed since its prior round gives that round's verdict, never an Approve:
/// it read nothing (realm @nick/craft, node #1054).
#[test]
fn a_round_that_read_nothing_softens_no_verdict_and_gives_no_approve() {
    for (prior, given) in [
        ("Approve", "Warning"),
        ("Approve (nothing to review)", "Warning"),
        ("Warning", "Warning"),
        ("Block", "Block"),
        ("INCOMPLETE", "INCOMPLETE"),
    ] {
        for light in [false, true] {
            let mut s = run(&[], light, ReScope::Fixes);
            s.chain.unchanged = Some(crate::rereview::unchanged::Unchanged {
                round: 1,
                head: "def".into(),
                verdict: prior.into(),
                of_fixes: false,
                gaps: Vec::new(),
            });
            s.exit = crate::rereview::unchanged::exit(&s.chain);
            let v = verdict(&s);
            assert_eq!(v, given, "{prior}");
            let line = verdict_line(&s, &v);
            assert!(line.starts_with(&format!("{given} — ")), "{line}");
            let named = format!("round 1's verdict was {prior}");
            assert!(line.contains(&named), "{line}");
            let capped = line.contains("this run read nothing, so it gives at most Warning");
            assert_eq!(capped, prior.starts_with("Approve"), "{line}");
        }
    }
}
