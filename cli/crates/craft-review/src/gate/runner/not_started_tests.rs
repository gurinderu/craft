//! How each tool the gate's budget never let start is said (realm @nick/craft, node #898): gh, the
//! dev-shell probe, and a budget spent before any run ended.

use std::time::Duration;

use super::super::devshell::why;
use super::{Ran, Runner};
use crate::gh::gh_said;

const NONE_ENDED: &str = "the gate's 0s time budget was spent before it, with no run ended";

fn spent() -> (tempfile::TempDir, Runner) {
    let d = tempfile::tempdir().unwrap();
    let r = Runner::new(Duration::ZERO, None, d.path().join("out"));
    (d, r)
}

#[test]
fn a_budget_spent_before_any_run_ended_says_so_in_a_sentence() {
    let (d, r) = spent();
    assert_eq!(
        r.run(d.path(), "sh", &["-c", "true"]),
        Ran::NotStarted(NONE_ENDED.into())
    );
    assert!(!d.path().join("out").exists(), "nothing was started");
}

#[test]
fn gh_the_budget_never_let_start_names_its_call_and_the_budget() {
    let (d, r) = spent();
    let Err(failed) = gh_said(
        &r,
        d.path(),
        &["api", "repos/o/r/commits/x/check-runs", "-q"],
    ) else {
        panic!("gh ran past its budget");
    };
    assert_eq!(
        failed.why,
        format!("gh api repos/o/r/commits/x/check-runs did not start: {NONE_ENDED}")
    );
    assert!(failed.stderr.is_empty());
}

#[test]
fn the_dev_shell_probe_the_budget_never_let_start_says_why() {
    let (d, r) = spent();
    let ran = r.run(d.path(), "nix", &["eval"]);
    assert_eq!(why(&ran), format!("did not start: {NONE_ENDED}"));
}
