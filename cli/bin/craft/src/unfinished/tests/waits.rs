//! A run whose own record waits in an intent retained over a conflicting record: no INCOMPLETE
//! record beside it, and the answer says where it waits and the store's own remedy — neither
//! "filed already" nor a loss.

use serde_json::json;

use super::super::send::WAITS;
use super::super::{Kind, filed_by};
use super::held::intended;
use super::landed::kept;
use super::{args, rows, store_of, triage};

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
    std::fs::write(store.path().join(name), r#"{"a":"a later writer"}"#).unwrap();
    kept(
        dir.path(),
        &json!({"record": "attempted", "file": "", "lost": []}),
    );
    let got = filed_by(Kind::Triage, &a, &w).unwrap();
    let intent = store.path().join(".filing-intents").join(name);
    assert_eq!(got["filed"], json!(false), "{got}");
    assert_eq!(got["lost"], json!([]), "not a loss: {got}");
    assert_eq!(got["file"], json!(intent), "{got}");
    assert_eq!(got["pending"], json!(intent), "{got}");
    let why = got["why"].as_str().unwrap();
    assert!(
        why.starts_with(&format!("{WAITS} at {}", intent.display())),
        "{why}"
    );
    assert!(!why.contains("filed already"), "{why}");
    assert!(
        why.contains("jq -j .record <intent> > <detail>"),
        "the store's remedy: {why}"
    );
    assert!(rows(store.path()).is_empty(), "{:?}", rows(store.path()));
}
