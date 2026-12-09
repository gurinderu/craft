use std::collections::BTreeSet;

use super::baseline::Signature;
use super::diags::Checked;
use super::judge::Judged;
use super::problems;

mod baseline;
mod cargo;
mod class;
mod classify;
mod compile_fail;
mod extract;
mod in_macro;
mod judge;
mod lay;
mod own_body;
mod question;
mod roots;
mod run;
mod shape;
mod skip;

pub fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

fn sig(code: &str) -> Signature {
    Signature {
        file: "skills/a.md".to_owned(),
        code: code.to_owned(),
        line: "x".to_owned(),
    }
}

#[test]
fn a_clean_run_has_no_problems() {
    let judged = Judged::default();
    assert!(problems(&judged, &Checked::default(), None, &BTreeSet::new()).is_empty());
}

/// A failed cargo run that named no block is the check kept from the examples, never a pass.
#[test]
fn cargo_failing_before_any_block_is_a_problem() {
    let judged = Judged::default();
    let said = problems(
        &judged,
        &Checked::default(),
        Some("no network"),
        &BTreeSet::new(),
    );
    assert_eq!(said.len(), 1);
    assert!(said[0].contains("could not check") && said[0].contains("no network"));
}

/// A run that failed because a block failed is that block's to judge.
#[test]
fn cargo_failing_on_a_block_is_left_to_the_verdict() {
    let mut checked = Checked::default();
    checked.errors.insert("b".to_owned(), Vec::new());
    assert!(problems(&Judged::default(), &checked, Some("x"), &BTreeSet::new()).is_empty());
}

#[test]
fn a_dependency_error_is_a_problem() {
    let checked = Checked {
        broken: vec!["error in serde".to_owned()],
        ..Checked::default()
    };
    let said = problems(&Judged::default(), &checked, None, &BTreeSet::new());
    assert!(said[0].contains("error in serde"));
}

#[test]
fn the_verdicts_problems_and_the_baselines_are_all_told() {
    let judged = Judged {
        problems: vec!["compile_fail compiled".to_owned()],
        suspects: [sig("E0308")].into(),
        ..Judged::default()
    };
    let said = problems(&judged, &Checked::default(), None, &[sig("E0599")].into());
    assert_eq!(said.len(), 3, "{said:?}");
    assert!(said[1].contains("not in the baseline") && said[1].contains("E0308"));
    assert!(said[2].contains("no longer occurs") && said[2].contains("E0599"));
}

#[test]
fn a_suspect_in_the_baseline_is_no_problem() {
    let judged = Judged {
        suspects: [sig("E0308")].into(),
        ..Judged::default()
    };
    assert!(problems(&judged, &Checked::default(), None, &[sig("E0308")].into()).is_empty());
}

/// A run cargo cut short, a block unreached: its stderr is told, and the baseline is not called stale on it.
#[test]
fn a_run_that_left_a_block_unreached_tells_cargo_and_spares_the_baseline() {
    let judged = Judged {
        unreached: true,
        problems: vec!["b: no result".to_owned()],
        ..Judged::default()
    };
    let mut checked = Checked::default();
    checked.errors.insert("a".to_owned(), Vec::new());
    let said = problems(
        &judged,
        &checked,
        Some("internal compiler error"),
        &[sig("E0599")].into(),
    );
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].contains("internal compiler error"));
}

/// A compiler killed by a signal leaves its target's errors partial: the run is cut short, the baseline spared.
#[test]
fn a_compiler_killed_by_a_signal_cuts_the_run_short() {
    let mut checked = Checked::default();
    checked.errors.insert("a".to_owned(), Vec::new());
    let stderr = "process didn't exit successfully: `rustc ...` (signal: 9, SIGKILL: kill)";
    let said = problems(
        &Judged::default(),
        &checked,
        Some(stderr),
        &[sig("E0599")].into(),
    );
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("SIGKILL"));
}
