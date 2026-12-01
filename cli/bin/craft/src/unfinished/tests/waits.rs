//! A record waiting in an intent retained over a conflicting record — the run's own, or the
//! driver's INCOMPLETE one — is said with where it waits and the store's own remedy, as
//! `content/parity/waits-cases.json` holds it: neither "filed already" nor a loss.

use std::path::Path;

use serde_json::{Value, json};

use super::super::{Kind, filed_by};
use super::held::intended;
use super::landed::kept;
use super::{args, rows, store_of, triage};

/// What the answer's `why` must be for a record waiting in `intent` over `detail`.
fn expected(case: &str, intent: &Path, detail: &Path) -> String {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../content/parity/waits-cases.json"
    );
    let cases: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    cases[case]
        .as_str()
        .unwrap()
        .replace("{intent}", &intent.display().to_string())
        .replace("{detail}", &detail.display().to_string())
}

fn waits(got: &Value, intent: &Path, why: &str) {
    assert_eq!(got["filed"], json!(false), "{got}");
    assert_eq!(got["lost"], json!([]), "not a loss: {got}");
    assert_eq!(got["file"], json!(intent), "{got}");
    assert_eq!(got["pending"], json!(intent), "{got}");
    assert_eq!(got["why"], json!(why));
}

#[test]
fn a_run_whose_record_waits_in_an_intent_retained_over_a_conflict_files_none_and_says_where() {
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
    let name = "2026-12-01T10-00-00Z-workflow-triage-findings.json";
    // A later writer's record where the intent's was to land: the intent is retained.
    let detail = store.path().join(name);
    std::fs::write(&detail, r#"{"a":"a later writer"}"#).unwrap();
    kept(
        dir.path(),
        &json!({"record": "attempted", "file": "", "lost": []}),
    );
    let got = filed_by(Kind::Triage, &a, &w).unwrap();
    let intent = store.path().join(".filing-intents").join(name);
    waits(&got, &intent, &expected("own", &intent, &detail));
    assert!(rows(store.path()).is_empty(), "{:?}", rows(store.path()));
}

#[test]
fn the_drivers_own_incomplete_record_waiting_in_a_retained_intent_is_said_waiting_not_lost() {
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
    // The stop's own INCOMPLETE record, left by a write killed after its intent and a later
    // writer's record laid where it was to land.
    let state = std::fs::read(dir.path().join("state.json")).unwrap();
    let stop = craft_store::identity::stop_identity("run-7", &state);
    intended(store.path(), "triage-findings", &stop);
    let name = "2026-12-01T10-00-00Z-workflow-triage-findings.json";
    let detail = store.path().join(name);
    std::fs::write(&detail, r#"{"a":"a later writer"}"#).unwrap();
    let got = filed_by(Kind::Triage, &a, &w).unwrap();
    let intent = store.path().join(".filing-intents").join(name);
    waits(&got, &intent, &expected("incomplete", &intent, &detail));
    assert!(rows(store.path()).is_empty(), "{:?}", rows(store.path()));
}
