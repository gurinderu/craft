//! What a run itself knows of the record of the pass it stands at — whether it kept it filed — and
//! the identity that record files under, which the store holds an INCOMPLETE record back for under
//! its lock (realm @nick/craft, node #757).

use std::path::Path;

use super::super::{Filed, filing_path, keep, landed, own_identity};
use crate::state::{AuditState, Recording};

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
fn a_run_knows_its_pass_record_landed_only_by_a_filing_of_that_pass_it_kept_filed() {
    let d = tempfile::tempdir().unwrap();
    let (dir, s) = (d.path(), at_pass(2, true));
    assert!(!landed(dir, &s), "nothing kept");
    kept(dir, 2, "attempted");
    assert!(!landed(dir, &s), "an attempt");
    kept(dir, 2, "filed");
    assert!(landed(dir, &s), "kept filed");
    assert!(
        !landed(dir, &at_pass(2, false)),
        "a run that does not record files none"
    );
    assert!(
        !landed(dir, &at_pass(3, true)),
        "the pass after it is its own"
    );
    std::fs::write(filing_path(dir), "{\"pass\": 2, \"rec").unwrap();
    assert!(!landed(dir, &s), "a torn filing: the store decides");
}

#[test]
fn the_pass_record_files_under_the_run_s_identity_and_the_pass() {
    let d = tempfile::tempdir().unwrap();
    assert_eq!(
        own_identity(d.path(), &at_pass(2, true)).as_deref(),
        Some("run-9#2")
    );
    assert_eq!(
        own_identity(d.path(), &at_pass(3, true)).as_deref(),
        Some("run-9#3")
    );
    assert_eq!(own_identity(d.path(), &at_pass(2, false)), None);
}
