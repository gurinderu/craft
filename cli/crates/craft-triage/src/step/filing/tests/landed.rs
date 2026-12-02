//! What the run itself knows of its own record — whether it kept it filed — and the identity that
//! record files under, which the store holds an INCOMPLETE record back for under its lock (realm
//! @nick/craft, node #684).

use std::path::Path;

use super::super::{Filed, filing_path, keep, landed, own_identity};
use super::run;
use crate::run::Recording;

fn kept(dir: &Path, record: &str) {
    let filed = Filed {
        record: record.into(),
        ..Filed::default()
    };
    keep(dir, &filed).unwrap();
}

#[test]
fn a_run_knows_its_record_landed_only_by_a_filing_it_kept_filed() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let s = run(Some(Recording {
        id: "run-9".into(),
        ..Recording::default()
    }));
    assert!(!landed(dir, &s), "nothing kept");
    kept(dir, "attempted");
    assert!(!landed(dir, &s), "an attempt");
    kept(dir, "filed");
    assert!(landed(dir, &s), "kept filed");
    assert!(
        !landed(dir, &run(None)),
        "a run that does not record files none"
    );
    std::fs::write(filing_path(dir), "{\"record\": \"fil").unwrap();
    assert!(!landed(dir, &s), "a torn filing: the store decides");
}

#[test]
fn the_run_s_own_record_files_under_the_identity_it_kept() {
    let d = tempfile::tempdir().unwrap();
    let s = run(Some(Recording {
        id: "run-9".into(),
        ..Recording::default()
    }));
    assert_eq!(own_identity(d.path(), &s).as_deref(), Some("run-9"));
    assert_eq!(own_identity(d.path(), &run(None)), None);
    let legacy = run(Some(Recording::default()));
    let named = craft_store::identity::run_identity("", d.path());
    assert_eq!(own_identity(d.path(), &legacy), Some(named));
}
