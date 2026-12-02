//! A triage or an audit killed after its own record landed and before it saved its finished
//! state: its record is the run's, and no INCOMPLETE record is filed beside it — whether it kept
//! its filing `filed`, or only its attempt while the store's index names the run.

use std::path::Path;

use craft_review::filing::{Call, Writer};
use serde_json::{Value, json};

use super::super::{Kind, filed_by};
use super::kinds::audit;
use super::{args, rows, store_of, triage};

/// The run's own record, landed in the store under `identity`.
pub(super) fn landed(w: &dyn Writer, run: &Path, repo: &Path, name: &str, identity: &str) {
    let request = json!({
        "repo": repo.display().to_string(),
        "session": "",
        "record": {"kind": "workflow", "name": name, "verdict": "Approve"},
        "retry": false,
        "identity": identity,
    });
    let got = w
        .write(&Call {
            run,
            root: "",
            command: "record",
            request: &request,
        })
        .unwrap();
    assert_eq!(got["ok"], json!(true), "{got}");
}

pub(super) fn kept(dir: &Path, filing: &Value) {
    std::fs::write(dir.join("filing.json"), filing.to_string()).unwrap();
}

pub(super) fn filed_already(got: &Value) {
    assert_eq!(got["filed"], json!(false), "{got}");
    assert!(
        got["why"]
            .as_str()
            .unwrap_or_default()
            .contains("filed already"),
        "{got}"
    );
}

#[test]
fn a_triage_whose_own_record_landed_files_no_incomplete_one() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let (w, a) = (store_of(store.path()), args(Some(dir.path())));
    triage(
        dir.path(),
        repo.path(),
        craft_triage::run::Phase::Plan,
        true,
    );
    kept(
        dir.path(),
        &json!({"record": "filed", "file": "/s/r.json", "lost": []}),
    );
    filed_already(&filed_by(Kind::Triage, &a, &w).unwrap());
    assert!(rows(store.path()).is_empty());
    landed(&w, dir.path(), repo.path(), "triage-findings", "run-7");
    kept(
        dir.path(),
        &json!({"record": "attempted", "file": "", "lost": []}),
    );
    filed_already(&filed_by(Kind::Triage, &a, &w).unwrap());
    assert_eq!(rows(store.path()).len(), 1);
}

#[test]
fn an_attempt_the_index_does_not_name_still_files_its_stop() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let (w, a) = (store_of(store.path()), args(Some(dir.path())));
    triage(
        dir.path(),
        repo.path(),
        craft_triage::run::Phase::Plan,
        true,
    );
    landed(&w, dir.path(), repo.path(), "triage-findings", "run-8");
    kept(
        dir.path(),
        &json!({"record": "attempted", "file": "", "lost": []}),
    );
    let got = filed_by(Kind::Triage, &a, &w).unwrap();
    assert_eq!(got["filed"], json!(true), "{got}");
    assert_eq!(rows(store.path()).len(), 2);
}

#[test]
fn an_audit_whose_pass_record_landed_files_no_incomplete_one_and_another_pass_does() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let (w, a) = (store_of(store.path()), args(Some(dir.path())));
    audit(dir.path(), repo.path(), craft_audit::state::Phase::Verify);
    kept(
        dir.path(),
        &json!({"pass": 2, "record": "filed", "file": "/s/r.json", "lost": []}),
    );
    filed_already(&filed_by(Kind::Audit, &a, &w).unwrap());
    let pass = |n: u32| {
        let run = craft_store::identity::run_identity("", dir.path());
        format!("{run}#{n}")
    };
    landed(&w, dir.path(), repo.path(), "audit", &pass(2));
    kept(
        dir.path(),
        &json!({"pass": 2, "record": "attempted", "file": "", "lost": []}),
    );
    filed_already(&filed_by(Kind::Audit, &a, &w).unwrap());
    assert_eq!(rows(store.path()).len(), 1);
    // The pass before landed; the pass the run stands at did not.
    kept(
        dir.path(),
        &json!({"pass": 1, "record": "filed", "file": "/s/r.json", "lost": []}),
    );
    std::fs::remove_file(store.path().join("index.jsonl")).unwrap();
    let got = filed_by(Kind::Audit, &a, &w).unwrap();
    assert_eq!(got["filed"], json!(true), "{got}");
}
