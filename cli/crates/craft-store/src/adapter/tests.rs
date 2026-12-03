//! A review's record filed under an identity: kept on the record, found by it however late, and
//! said found; one filed under none answered as the JavaScript writer answered it.

use super::{Env, record};
use crate::js::{Js, Obj, parse};

fn env(store: &std::path::Path) -> Env {
    Env {
        store: store.into(),
        craft_commit: None,
        now: 1_700_000_000_000,
    }
}

/// A finalize of a stopped review's record for `repo`, under `identity`.
fn asked(repo: &str, identity: &str, retry: bool) -> Obj {
    let text = format!(
        r#"{{"repo":{repo:?},"session":"s-1","retry":{retry},"identity":{identity:?},"step":{{"run":"/run","done":true,"report":"/run/report.md","verdict":"INCOMPLETE","line":"","notRun":["stopped"],"findings":[]}}}}"#
    );
    parse(&text).unwrap().as_obj().unwrap().clone()
}

#[test]
fn a_record_filed_under_an_identity_is_found_by_it_however_late_and_said_found() {
    let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let at = repo.path().display().to_string();
    let first = record(&asked(&at, "run#unfinished-1", false), &env(store.path()));
    assert_eq!(first.get("ok"), Some(&Js::Bool(true)), "{first:?}");
    assert_eq!(first.get("already"), None, "{first:?}");
    let filed = first.text("file").unwrap().to_owned();
    let landed = std::fs::read_to_string(&filed).unwrap();
    assert!(
        landed.contains(r#""filingId": "run#unfinished-1""#),
        "{landed}"
    );
    std::fs::remove_dir_all(store.path().join(".finalize-proofs")).unwrap();
    let again = record(&asked(&at, "run#unfinished-1", true), &env(store.path()));
    assert_eq!(again.get("ok"), Some(&Js::Bool(true)), "{again:?}");
    assert_eq!(again.get("already"), Some(&Js::Bool(true)), "{again:?}");
    assert_eq!(again.text("file").unwrap(), filed);
    let index = std::fs::read_to_string(store.path().join("index.jsonl")).unwrap();
    assert_eq!(index.lines().count(), 1, "{index}");
}

#[test]
fn a_record_filed_under_no_identity_is_answered_as_before() {
    let (repo, store) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let at = repo.path().display().to_string();
    let first = record(&asked(&at, "", false), &env(store.path()));
    let again = record(&asked(&at, "", true), &env(store.path()));
    assert_eq!(again.get("ok"), Some(&Js::Bool(true)), "{again:?}");
    assert_eq!(again.get("already"), None, "{again:?}");
    assert_eq!(again.text("file").unwrap(), first.text("file").unwrap());
    let filed = std::fs::read_to_string(first.text("file").unwrap()).unwrap();
    assert!(!filed.contains("filingId"), "{filed}");
}
