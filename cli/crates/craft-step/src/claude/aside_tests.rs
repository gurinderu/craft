//! A round set aside with no lock on the run — its submit found another process holding it —
//! reaches the next step that takes observations under the lock: its notes kept, its deadlines
//! abandoned, as its own submit would have; and the files are gone once the run holds them.

use serde_json::json;

use super::super::{memo, noted, observed, set_aside, submitted};
use super::{MISSING, RUST, note_now, obs, submit_now};
use crate::take;

/// The rounds' files set aside in `dir`, observations and notes.
fn asides(dir: &std::path::Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".aside-") || n.contains(".taken-"))
        .collect();
    names.sort();
    names
}

fn cut() -> serde_json::Value {
    json!([
        {"id": "a", "on": "named", "agent": RUST, "got": "threw", "said": MISSING},
        {"id": "a", "on": "default", "agent": RUST, "got": "answered"},
        {"id": "z", "on": "default", "got": "deadline"},
    ])
}

#[test]
fn a_round_set_aside_reaches_the_resume_s_notes_and_abandons_its_deadlines() {
    let d = tempfile::tempdir().unwrap();
    let wrote = set_aside(d.path(), Some(&obs(2, cut())), &["said by the host".into()]).unwrap();
    assert_eq!(wrote.len(), 2, "{wrote:?}");
    assert!(wrote.iter().all(|p| p.exists()));
    assert!(
        !observed::file(d.path()).exists(),
        "the run's own file untouched"
    );
    assert!(noted::left(d.path()).is_some_and(|l| wrote.contains(&l)));
    let taken = submit_now(d.path(), None, true).unwrap();
    assert_eq!(taken.abandoned, ["z"], "{taken:?}");
    let kept = noted::kept(d.path());
    assert!(
        kept.iter()
            .any(|n| n.starts_with("round 2: 1 task(s) on `craft:rust-reviewer`")),
        "{kept:?}"
    );
    assert!(kept.contains(&"said by the host".to_owned()), "{kept:?}");
    assert!(
        memo::load(d.path()).retired.is_empty(),
        "an earlier session's round retires nothing in the resume"
    );
    assert_eq!(
        observed::kept(d.path()).len(),
        1,
        "held by the run's file now"
    );
    assert_eq!(
        asides(d.path())
            .iter()
            .filter(|n| n.starts_with("host-observed"))
            .count(),
        0,
        "the observations' file taken and forgotten"
    );
    noted::forget(d.path());
    submitted(d.path());
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
    assert_eq!(noted::left(d.path()), None);
}

#[test]
fn a_note_step_takes_a_round_set_aside_and_a_later_one_waits() {
    let d = tempfile::tempdir().unwrap();
    set_aside(d.path(), Some(&obs(1, cut())), &[]).unwrap();
    let held = note_now(d.path(), None, &[], &[]).unwrap();
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(observed::kept(d.path())[0].round, 1);
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
    // One set aside after the note step took its files waits for the next step.
    set_aside(d.path(), Some(&obs(2, cut())), &[]).unwrap();
    assert_eq!(asides(d.path()).len(), 1);
    let taken = submit_now(d.path(), None, false).unwrap();
    assert_eq!(taken.abandoned, ["z"]);
    assert_eq!(observed::kept(d.path()).len(), 2);
    assert!(asides(d.path()).is_empty());
}

#[test]
fn nothing_observed_sets_nothing_aside_and_unreadable_observations_set_a_note_aside() {
    let d = tempfile::tempdir().unwrap();
    assert!(set_aside(d.path(), None, &[]).unwrap().is_empty());
    assert!(
        set_aside(d.path(), Some(&obs(1, json!([]))), &[])
            .unwrap()
            .is_empty()
    );
    assert!(asides(d.path()).is_empty());
    let wrote = set_aside(d.path(), Some("{not json"), &[]).unwrap();
    assert_eq!(wrote.len(), 1);
    let kept = noted::kept(d.path());
    assert_eq!(kept.len(), 1, "{kept:?}");
}

/// A round set aside that no driver's submit takes — the native driver resumed the run — still
/// gives its notes to the step that takes the run's answers, and is gone once that step forgets.
#[test]
fn a_round_set_aside_gives_its_notes_to_a_step_that_takes_no_observations() {
    let d = tempfile::tempdir().unwrap();
    set_aside(d.path(), Some(&obs(4, cut())), &[]).unwrap();
    let mut all = Vec::new();
    take::note(&mut all, &noted::kept(d.path()));
    assert!(
        all.iter()
            .any(|n| n.starts_with("round 4: 1 task(s) on `craft:rust-reviewer`")),
        "{all:?}"
    );
    assert_eq!(noted::kept(d.path()), all, "taken again until forgotten");
    noted::forget(d.path());
    assert!(asides(d.path()).is_empty(), "{:?}", asides(d.path()));
    assert!(noted::kept(d.path()).is_empty());
}
