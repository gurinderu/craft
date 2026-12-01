//! The run's own record the store holds however the run's filing was left: under a torn
//! `filing.json`, or as the filing intent a writer killed before its index row left behind, which
//! the next write replays. Either way no INCOMPLETE record is filed beside it.

use std::path::Path;

use serde_json::{Value, json};

use super::super::{Kind, filed_by};
use super::kinds::audit;
use super::landed::{filed_already, kept, landed};
use super::{args, rows, store_of, triage};

/// The intent a writer killed after publishing it leaves for the record filing `identity`.
fn intended(store: &Path, name: &str, identity: &str) {
    left(store, name, identity, false);
}

/// What a writer filing `identity` leaves killed after its intent, or after its detail too.
fn left(store: &Path, name: &str, identity: &str, detail: bool) {
    let file = format!("2026-12-01T10-00-00Z-workflow-{name}.json");
    let record = json!({"ts": "2026-12-01T10-00-00Z", "kind": "workflow", "name": name,
        "verdict": "Approve", "filingId": identity});
    let text = serde_json::to_string_pretty(&record).unwrap();
    let intent = json!({"file": file, "before": null, "proofs": [], "finalizing": "",
        "record": text});
    let dir = store.join(".filing-intents");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(&file), intent.to_string()).unwrap();
    if detail {
        std::fs::write(store.join(&file), &text).unwrap();
    }
}

#[test]
fn a_write_left_after_its_intent_or_its_detail_files_no_incomplete_record_beside_it() {
    for detail in [false, true] {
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
        left(store.path(), "triage-findings", "run-7", detail);
        kept(
            dir.path(),
            &json!({"record": "attempted", "file": "", "lost": []}),
        );
        filed_already(&filed_by(Kind::Triage, &a, &w).unwrap());
        assert_eq!(
            identities(store.path()),
            [json!("run-7")],
            "detail {detail}: replayed"
        );
    }
}

fn torn(dir: &Path) {
    std::fs::write(dir.join("filing.json"), "{\"record\": \"attem").unwrap();
}

fn identities(store: &Path) -> Vec<Value> {
    rows(store).iter().map(|r| r["filingId"].clone()).collect()
}

#[test]
fn a_triage_whose_record_the_store_holds_files_none_under_a_torn_or_pending_filing() {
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
    intended(store.path(), "triage-findings", "run-7");
    kept(
        dir.path(),
        &json!({"record": "attempted", "file": "", "lost": []}),
    );
    filed_already(&filed_by(Kind::Triage, &a, &w).unwrap());
    torn(dir.path());
    filed_already(&filed_by(Kind::Triage, &a, &w).unwrap());
    // The next write replays the intent: the run's record, and nothing of the run's beside it.
    landed(&w, dir.path(), repo.path(), "review", "other");
    assert_eq!(identities(store.path()), [json!("run-7"), json!("other")]);
    filed_already(&filed_by(Kind::Triage, &a, &w).unwrap());
    assert_eq!(rows(store.path()).len(), 2);
}

#[test]
fn an_audit_whose_pass_record_the_store_holds_files_none_under_a_torn_or_pending_filing() {
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let (w, a) = (store_of(store.path()), args(Some(dir.path())));
    audit(dir.path(), repo.path(), craft_audit::state::Phase::Verify);
    let run = craft_store::identity::run_identity("", dir.path());
    intended(store.path(), "audit", &format!("{run}#2"));
    torn(dir.path());
    filed_already(&filed_by(Kind::Audit, &a, &w).unwrap());
    std::fs::remove_dir_all(store.path().join(".filing-intents")).unwrap();
    landed(&w, dir.path(), repo.path(), "audit", &format!("{run}#2"));
    filed_already(&filed_by(Kind::Audit, &a, &w).unwrap());
    // Pass 1's record, really in the index, is not pass 2's.
    std::fs::remove_file(store.path().join("index.jsonl")).unwrap();
    landed(&w, dir.path(), repo.path(), "audit", &format!("{run}#1"));
    assert_eq!(identities(store.path()), [json!(format!("{run}#1"))]);
    let got = filed_by(Kind::Audit, &a, &w).unwrap();
    assert_eq!(got["filed"], json!(true), "{got}");
    assert_eq!(rows(store.path()).len(), 2);
}

#[test]
fn a_run_whose_record_waits_in_an_intent_retained_over_a_conflict_files_none_beside_it() {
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
    intended(store.path(), "triage-findings", "run-7");
    // A later writer's detail where the intent's record was to land: the intent is retained.
    let detail = store
        .path()
        .join("2026-12-01T10-00-00Z-workflow-triage-findings.json");
    std::fs::write(&detail, r#"{"a":"a later writer"}"#).unwrap();
    kept(
        dir.path(),
        &json!({"record": "attempted", "file": "", "lost": []}),
    );
    filed_already(&filed_by(Kind::Triage, &a, &w).unwrap());
    assert!(rows(store.path()).is_empty(), "{:?}", rows(store.path()));
}
