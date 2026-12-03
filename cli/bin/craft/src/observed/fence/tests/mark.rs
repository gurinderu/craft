//! The mark is set in the kind's own state, keeping all else it held and the stop its INCOMPLETE
//! record names; a run with no state is left as it is, and one whose state cannot be read says why.

use super::super::mark;
use crate::unfinished::Kind;

#[test]
fn the_mark_is_set_in_the_kind_s_own_state_keeping_all_else() {
    let (dir, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = dir.path();
    let held = craft_step::claude::lock::hold(run).unwrap();
    crate::unfinished::tests::triage(run, repo.path(), craft_triage::run::Phase::Validate, true);
    let before = craft_triage::state::load(run).unwrap();
    mark(&held, Kind::Triage, run).unwrap();
    let after = craft_triage::state::load(run).unwrap();
    assert!(after.recovered_stop && craft_step::recovered::marked(run));
    assert_eq!(
        craft_triage::state::TriageState {
            recovered_stop: false,
            ..after
        },
        before
    );
    crate::unfinished::tests::kinds::audit(run, repo.path(), craft_audit::state::Phase::Lens);
    mark(&held, Kind::Audit, run).unwrap();
    assert!(craft_audit::state::load(run).unwrap().recovered_stop);
}

#[test]
fn a_state_that_cannot_be_read_is_not_marked_and_says_why() {
    let d = tempfile::tempdir().unwrap();
    let held = craft_step::claude::lock::hold(d.path()).unwrap();
    for kind in [Kind::Review, Kind::Triage, Kind::Audit] {
        mark(&held, kind, d.path()).expect("no state: nothing to mark");
    }
    assert!(!d.path().join("state.json").exists(), "none written");
    std::fs::write(d.path().join("state.json"), "{").unwrap();
    for kind in [Kind::Review, Kind::Triage, Kind::Audit] {
        let e = mark(&held, kind, d.path()).unwrap_err();
        assert!(format!("{e:#}").contains("marking the stop in"), "{e:#}");
    }
    assert!(!craft_step::recovered::marked(d.path()));
}

#[test]
fn a_mark_leaves_the_stop_the_incomplete_record_names_as_it_was() {
    let (dir, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let run = dir.path();
    let held = craft_step::claude::lock::hold(run).unwrap();
    let state = || std::fs::read(run.join("state.json")).unwrap();
    crate::unfinished::tests::triage(run, repo.path(), craft_triage::run::Phase::Validate, true);
    let before = state();
    mark(&held, Kind::Triage, run).unwrap();
    assert_ne!(state(), before);
    assert_eq!(craft_step::recovered::unmarked(&state()), before.as_slice());
    crate::unfinished::tests::kinds::audit(run, repo.path(), craft_audit::state::Phase::Lens);
    let before = state();
    mark(&held, Kind::Audit, run).unwrap();
    assert_eq!(craft_step::recovered::unmarked(&state()), before.as_slice());
}
