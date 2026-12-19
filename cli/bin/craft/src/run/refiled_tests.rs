//! A run a recovery marked stopped whose INCOMPLETE record did not land is filed once when a plain
//! submit is refused on it, for the cause the mark names; one whose record landed is filed no
//! second time.

use std::path::Path;

use craft_review::filing::{StopCause, UNFINISHED, Writer};
use serde_json::{Value, json};

use super::{FILED_ALREADY, FILED_NOW, NOT_LANDED, Refiled, refiled};
use crate::unfinished::Kind;
use crate::unfinished::tests::{rows, store_of, triage};

pub(super) const KINDS: [Kind; 3] = [Kind::Review, Kind::Triage, Kind::Audit];

/// A run of `kind` in `dir`, standing short of its end and filing a record, then marked stopped
/// for `cause` as a recovery marks it before its filing.
pub(super) fn marked(kind: Kind, (dir, repo): (&Path, &Path), w: &dyn Writer, cause: StopCause) {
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
    craft_step::recovered::mark(dir, crate::unfinished::cause::key(cause)).unwrap();
    assert!(craft_step::recovered::marked(dir), "{kind:?}");
}

/// [`refiled`] under the run's lock, as the refusing submit holds it.
pub(super) fn refile(kind: Kind, run: &Path, w: &dyn Writer) -> Refiled {
    let held = craft_step::claude::lock::hold(run).unwrap();
    refiled(&held, kind, run, w)
}

/// The recovery's own filing of the stop it marked for `cause`, through `w`.
pub(super) fn recovered(kind: Kind, run: &Path, w: &dyn Writer, cause: StopCause) -> Value {
    let lines = crate::unfinished::stopped_lines(cause);
    crate::unfinished::run::filed(kind, run, &lines, None, w).unwrap()
}

/// The `notRun` lines of every INCOMPLETE record in `store`.
pub(super) fn not_run(store: &Path) -> Vec<Value> {
    let mut found = Vec::new();
    let mut left = vec![store.to_path_buf()];
    while let Some(d) = left.pop() {
        for path in std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().path()) {
            if path.is_dir() {
                left.push(path);
            } else if path.extension().is_some_and(|e| e == "json") {
                let text = std::fs::read_to_string(&path).unwrap();
                let rec: Value = serde_json::from_str(&text).unwrap_or_default();
                if rec["verdict"] == json!("INCOMPLETE") {
                    found.push(rec["notRun"].clone());
                }
            }
        }
    }
    found
}

/// The line a kind says for a stop whose record landed now.
pub(super) fn landed(kind: Kind) -> &'static str {
    if kind == Kind::Review {
        FILED_NOW
    } else {
        "The stop's INCOMPLETE record is in the run store."
    }
}

#[test]
fn a_marked_run_whose_record_did_not_land_is_filed_once_for_its_cause() {
    for kind in KINDS {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let w = store_of(store.path());
        marked(kind, (dir.path(), repo.path()), &w, StopCause::Host);
        let first = refile(kind, dir.path(), &w);
        assert_eq!(first.line, landed(kind), "{kind:?}: {first:?}");
        assert!(first.lost.is_empty(), "{kind:?}: {first:?}");
        assert_eq!(
            not_run(store.path()),
            [json!([UNFINISHED, StopCause::Host.note()])],
            "{kind:?}: the cause the mark names"
        );
        refile(kind, dir.path(), &w);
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
        marked(kind, (dir.path(), repo.path()), &w, StopCause::Limit);
        let first = recovered(kind, dir.path(), &w, StopCause::Limit);
        assert_eq!(first["filed"], json!(true), "{kind:?}: {first}");
        let again = refile(kind, dir.path(), &w);
        assert!(again.lost.is_empty(), "{kind:?}: {again:?}");
        assert_eq!(rows(store.path()).len(), 1, "{kind:?}: no second record");
        if kind == Kind::Review {
            assert_eq!(again.line, FILED_ALREADY, "{again:?}");
        }
    }
}

/// A mark naming a cause this binary does not know — as a release before `rate` reads one a later
/// release set — files the stop again as a lost step's, under the stop's own identity: the record
/// the recovery filed for its cause stands, never a second (realm @nick/craft, node #921).
#[test]
fn a_mark_naming_an_unknown_cause_files_no_second_record_of_its_stop() {
    for kind in KINDS {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        let w = store_of(store.path());
        marked(kind, (dir.path(), repo.path()), &w, StopCause::Rate);
        let first = recovered(kind, dir.path(), &w, StopCause::Rate);
        assert_eq!(first["filed"], json!(true), "{kind:?}: {first}");
        craft_step::recovered::mark(dir.path(), "later").unwrap();
        let again = refile(kind, dir.path(), &w);
        assert!(again.lost.is_empty(), "{kind:?}: {again:?}");
        assert_eq!(
            not_run(store.path()),
            [json!([UNFINISHED, StopCause::Rate.note()])],
            "{kind:?}: the recovery's record stands alone"
        );
    }
}

#[test]
fn a_filing_that_could_not_run_is_said_lost() {
    let dir = tempfile::tempdir().unwrap();
    let store = tempfile::tempdir().unwrap();
    let got = refile(Kind::Triage, dir.path(), &store_of(store.path()));
    assert_eq!(got.line, NOT_LANDED, "{got:?}");
    assert!(
        got.lost.len() == 1 && got.lost[0].starts_with("the run record — "),
        "{got:?}"
    );
    assert!(rows(store.path()).is_empty());
}

#[test]
fn a_filing_that_says_why_it_filed_nothing_is_not_said_lost_for_what_was_lost_beside_it() {
    let filed = serde_json::json!({"filed": false, "lost": ["the run's stop mark — read-only"],
        "why": "the run's own record was filed already"});
    let got = super::read(&filed);
    assert_eq!(
        got.line,
        "No INCOMPLETE record of the stop was filed now: the run's own record was filed already.",
        "{got:?}"
    );
    assert_eq!(got.lost, ["the run's stop mark — read-only"]);
    let landed =
        serde_json::json!({"filed": true, "lost": ["the run's stop mark — x"], "why": "y"});
    assert_eq!(
        super::read(&landed).line,
        "The stop's INCOMPLETE record is in the run store."
    );
}

#[test]
fn a_refused_review_retry_writes_its_incomplete_round_link_and_surfaces_unlinked_separately() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = store_of(store.path());
    marked(
        Kind::Review,
        (dir.path(), repo.path()),
        &w,
        StopCause::Limit,
    );
    let mut state = craft_review::state::load(dir.path()).unwrap();
    state.chain.repo = "/r".into();
    state.chain.branch = Some("feat".into());
    state.chain.round = 1;
    craft_review::state::save(dir.path(), &state).unwrap();
    let got = refile(Kind::Review, dir.path(), &w);
    assert!(got.lost.is_empty(), "{got:?}");
    assert!(got.unlinked.is_none(), "{got:?}");
    assert!(
        craft_review::chain::record_path(dir.path()).exists(),
        "recovery-refusal retry must leave the incomplete round.json"
    );
    // When round.json cannot be written, unlinked is reported apart from telemetry lost.
    std::fs::remove_file(craft_review::chain::record_path(dir.path())).unwrap();
    std::fs::create_dir(craft_review::chain::record_path(dir.path())).unwrap();
    let got = refile(Kind::Review, dir.path(), &w);
    assert!(got.lost.is_empty(), "not in telemetry lost: {got:?}");
    assert!(
        got.unlinked
            .as_deref()
            .is_some_and(|u| u.starts_with(craft_review::rereview::interrupted::NOT_LEFT)),
        "{got:?}"
    );
}

#[path = "refusal_tests.rs"]
mod refusal;

#[path = "refiled_failed_tests.rs"]
mod failed;
