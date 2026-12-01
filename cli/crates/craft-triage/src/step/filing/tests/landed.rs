//! Whether the run's own record landed: its filing kept `filed`, or its attempt kept while the
//! store's index names the run's identity (realm @nick/craft, node #684).

use std::path::Path;

use super::super::{Filed, keep, landed};
use super::run;
use crate::run::Recording;

fn indexed(store: &Path, id: &str) {
    let row = format!(
        r#"{{"ts":"2026-12-01T10-00-00Z","kind":"workflow","name":"triage-findings","filingId":"{id}"}}"#
    );
    std::fs::write(store.join("index.jsonl"), format!("{row}\n")).unwrap();
    std::fs::write(
        store.join("2026-12-01T10-00-00Z-workflow-triage-findings.json"),
        "{}",
    )
    .unwrap();
}

/// The intent a writer killed after publishing it leaves for the record filing `id`.
fn intended(store: &Path, name: &str, id: &str) {
    let record = serde_json::json!({"kind": "workflow", "name": name, "filingId": id});
    let intent = serde_json::json!({"file": format!("2026-12-01T10-00-00Z-workflow-{name}.json"),
        "before": null, "proofs": [], "finalizing": "",
        "record": serde_json::to_string_pretty(&record).unwrap()});
    let dir = store.join(".filing-intents");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join(format!("{name}.json")), intent.to_string()).unwrap();
}

fn kept(dir: &Path, record: &str) {
    let filed = Filed {
        record: record.into(),
        ..Filed::default()
    };
    keep(dir, &filed).unwrap();
}

#[test]
fn a_run_whose_record_landed_is_known_by_its_kept_filing_or_by_the_index() {
    let (d, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let s = run(Some(Recording {
        id: "run-9".into(),
        ..Recording::default()
    }));
    let (dir, at) = (d.path(), Some(store.path()));
    assert!(!landed(dir, &s, at), "nothing kept, nothing landed");
    kept(dir, "filed");
    assert!(landed(dir, &s, None), "kept filed");
    assert!(
        !landed(dir, &run(None), None),
        "a run that does not record files none"
    );
    kept(dir, "attempted");
    assert!(!landed(dir, &s, None), "an attempt alone, no store to ask");
    assert!(!landed(dir, &s, at), "an attempt the index does not name");
    indexed(store.path(), "run-8");
    assert!(!landed(dir, &s, at), "another run's row");
    indexed(store.path(), "run-9");
    assert!(landed(dir, &s, at), "an attempt the index names");
    std::fs::write(super::super::filing_path(dir), "{\"record\": \"att").unwrap();
    assert!(
        landed(dir, &s, at),
        "a torn filing, the record in the index"
    );
    assert!(!landed(dir, &s, None), "a torn filing, no store to ask");
    std::fs::remove_file(store.path().join("index.jsonl")).unwrap();
    assert!(!landed(dir, &s, at), "a torn filing, nothing in the store");
    intended(store.path(), "triage-findings", "run-8");
    assert!(!landed(dir, &s, at), "another run's intent");
    intended(store.path(), "triage-findings", "run-9");
    assert!(
        landed(dir, &s, at),
        "a torn filing, the record a pending intent"
    );
}
