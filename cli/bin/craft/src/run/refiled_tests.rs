//! A run a recovery marked stopped whose INCOMPLETE record did not land is filed once when a plain
//! submit is refused on it; one whose record landed is filed no second time.

use std::path::Path;

use serde_json::json;

use super::refiled;
use crate::unfinished::Kind;
use crate::unfinished::tests::{rows, store_of, triage};

/// A run of `kind` in `dir`, standing short of its end and filing a record, then marked stopped
/// as a recovery marks it before its filing.
fn marked(kind: Kind, dir: &Path, repo: &Path, w: &dyn craft_review::filing::Writer) {
    match kind {
        Kind::Review => {
            super::super::marked_tests::review(dir, repo);
            let ctx = craft_review::filing::Ctx {
                repo: repo.display().to_string(),
                root: Some(String::new()),
                craft_version: "0.62.0".into(),
                ..craft_review::filing::Ctx::default()
            };
            let step = json!({"run": dir, "done": false, "tasks": [], "phase": "verify"});
            craft_review::filing::open(dir, ctx, "", &step, w);
        }
        Kind::Triage => triage(dir, repo, craft_triage::run::Phase::Validate, true),
        Kind::Audit => {
            crate::unfinished::tests::kinds::audit(dir, repo, craft_audit::state::Phase::Lens);
        }
    }
    craft_step::recovered::mark(dir).unwrap();
    assert!(craft_step::recovered::marked(dir), "{kind:?}");
}

const KINDS: [Kind; 3] = [Kind::Review, Kind::Triage, Kind::Audit];

#[test]
fn a_marked_run_whose_record_did_not_land_is_filed_once() {
    for kind in KINDS {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let w = store_of(store.path());
        marked(kind, dir.path(), repo.path(), &w);
        let first = refiled(kind, dir.path(), &w);
        assert_eq!(
            first.line, "The stop's INCOMPLETE record is in the run store.",
            "{kind:?}: {first:?}"
        );
        assert!(first.lost.is_empty(), "{kind:?}: {first:?}");
        let index = rows(store.path());
        assert_eq!(index.len(), 1, "{kind:?}: {index:?}");
        assert_eq!(index[0]["verdict"], json!("INCOMPLETE"), "{kind:?}");
        refiled(kind, dir.path(), &w);
        assert_eq!(rows(store.path()).len(), 1, "{kind:?}: filed once");
    }
}

#[test]
fn a_marked_run_whose_recovery_filed_its_record_is_filed_no_second_time() {
    for kind in KINDS {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let w = store_of(store.path());
        marked(kind, dir.path(), repo.path(), &w);
        let lines = crate::unfinished::stopped_lines(craft_review::filing::StopCause::Limit);
        let recovered = crate::unfinished::run::filed(kind, dir.path(), &lines, None, &w).unwrap();
        assert_eq!(recovered["filed"], json!(true), "{kind:?}: {recovered}");
        let again = refiled(kind, dir.path(), &w);
        assert!(again.lost.is_empty(), "{kind:?}: {again:?}");
        assert_eq!(rows(store.path()).len(), 1, "{kind:?}: no second record");
    }
}

#[test]
fn a_filing_that_could_not_run_is_said_lost() {
    let dir = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let got = refiled(Kind::Triage, dir.path(), &store_of(store.path()));
    assert_eq!(
        got.line, "The stop's INCOMPLETE record did not land; what was lost is said below.",
        "{got:?}"
    );
    assert!(
        got.lost.len() == 1 && got.lost[0].starts_with("the run record — "),
        "{got:?}"
    );
    assert!(rows(store.path()).is_empty());
}

#[test]
fn the_stop_is_filed_again_under_the_run_s_lock() {
    crate::run::locked_tests::waits_for_the_lock(|run| {
        let store = tempfile::tempdir().unwrap();
        refiled(Kind::Triage, run, &store_of(store.path())).line
    });
}
