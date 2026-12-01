//! Whether the record of the pass a run stands at landed: its filing of that pass kept `filed`,
//! or its attempt kept while the store's index names the pass (realm @nick/craft, node #757).

use std::path::Path;

use super::super::{Filed, keep, landed};
use crate::state::{AuditState, Recording};

fn indexed(store: &Path, id: &str) {
    let row = format!(
        r#"{{"ts":"2026-12-01T10-00-00Z","kind":"workflow","name":"audit","filingId":"{id}"}}"#
    );
    std::fs::write(store.join("index.jsonl"), format!("{row}\n")).unwrap();
    std::fs::write(store.join("2026-12-01T10-00-00Z-workflow-audit.json"), "{}").unwrap();
}

fn kept(dir: &Path, pass: u32, record: &str) {
    let filed = Filed {
        pass,
        record: record.into(),
        ..Filed::default()
    };
    keep(dir, &filed).unwrap();
}

fn at_pass(pass: u32, record: bool) -> AuditState {
    let mut s = crate::report::tests::state(&[]);
    s.pass = pass;
    s.args.record = record.then(|| Recording {
        id: "run-9".into(),
        ..Recording::default()
    });
    s
}

#[test]
fn a_pass_whose_record_landed_is_known_by_its_kept_filing_or_by_the_index() {
    let (d, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (dir, at, s) = (d.path(), Some(store.path()), at_pass(2, true));
    assert!(!landed(dir, &s, at), "nothing kept, nothing landed");
    kept(dir, 2, "filed");
    assert!(landed(dir, &s, None), "kept filed");
    assert!(
        !landed(dir, &at_pass(2, false), None),
        "a run that does not record files none"
    );
    assert!(
        !landed(dir, &at_pass(3, true), None),
        "the pass after it is its own"
    );
    kept(dir, 2, "attempted");
    assert!(!landed(dir, &s, None), "an attempt alone, no store to ask");
    indexed(store.path(), "run-9#1");
    assert!(!landed(dir, &s, at), "the pass before's row");
    indexed(store.path(), "run-9#2");
    assert!(landed(dir, &s, at), "an attempt the index names");
    kept(dir, 1, "attempted");
    assert!(!landed(dir, &s, at), "an attempt of another pass");
}
