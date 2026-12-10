//! What the semgrep thread beside the clippy runs comes to in the track.

use super::super::Status;
use super::super::check::Acc;
use super::folded;

#[test]
fn a_semgrep_thread_that_panicked_leaves_semgrep_unanswered_and_the_track_unknown() {
    let mut acc = Acc::default();
    acc.check(Status::Pass);
    folded(&mut acc, Err(Box::new("boom")));
    assert_eq!(acc.status, Some(Status::Unknown));
    assert_eq!(acc.unanswered, ["semgrep stopped unexpectedly"]);
}

#[test]
fn a_semgrep_thread_that_answered_is_folded_in() {
    let mut acc = Acc::default();
    acc.check(Status::Pass);
    let mut own = Acc::default();
    own.parts.push("semgrep: 0 result(s)".into());
    folded(&mut acc, Ok(own));
    assert_eq!(acc.status, Some(Status::Pass));
    assert!(acc.unanswered.is_empty());
    assert_eq!(acc.parts, ["semgrep: 0 result(s)"]);
}
