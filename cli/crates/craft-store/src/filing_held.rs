//! A write bound not to stand beside a record (`unless`) decides under the lock, once the pending
//! intents are replayed: a killed writer's intent lands first and holds the write back by its index
//! row; one retained over a conflicting detail — which lands once that detail is moved aside or
//! gone — holds it back as it stands (realm @nick/craft, #684).
use super::crash::{details, killed_as, raw, writing};
use crate::git::GitId;
use crate::js::Js;
use crate::proof::ProofAt;
use crate::write::{Proof, write_proven};
use std::path::{Path, PathBuf};

/// The INCOMPLETE record bound not to stand beside `unless`, written straight through the
/// writer — no finalize replaying the intents before it.
fn beside(store: &Path, unless: &str) -> (PathBuf, bool) {
    let stop = raw()
        .with("verdict", Js::str("INCOMPLETE"))
        .with(crate::identity::FIELD, Js::str("run-1#1#unfinished-1"));
    let w = writing(store);
    let at = ProofAt {
        store,
        dir: "",
        project: "/p",
    };
    let proof = Proof {
        raw: &stop,
        at,
        retry: false,
        warnings: &[],
        finalizing: None,
        unless: Some(unless),
    };
    let (file, _, held) = write_proven(&stop, &w, &GitId::default(), None, Some(proof)).unwrap();
    (file, held)
}

/// The one intent the killed writer left, and the detail it names.
fn intent(store: &Path) -> (PathBuf, PathBuf) {
    let dir = store.join(super::INTENTS);
    let path = std::fs::read_dir(&dir)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let held: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let detail = store.join(held["file"].as_str().unwrap());
    (path, detail)
}

fn indexed(store: &Path) -> String {
    std::fs::read_to_string(store.join("index.jsonl")).unwrap_or_default()
}

#[test]
fn a_killed_writers_intent_is_replayed_before_it_holds_the_write_back() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join(".partial/run")).unwrap();
    killed_as("intent", d.path(), Some("run-1#1"));
    let (_, detail) = intent(d.path());
    let (file, held) = beside(d.path(), "run-1#1");
    assert!(held);
    assert_eq!(file, detail, "the replayed record, not its intent");
    assert!(indexed(d.path()).contains(r#""filingId":"run-1#1""#));
    assert_eq!(details(d.path()), 1);
}

#[test]
fn an_intent_retained_over_a_conflicting_detail_holds_the_write_back_until_it_lands() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join(".partial/run")).unwrap();
    killed_as("intent", d.path(), Some("run-1#1"));
    let (path, detail) = intent(d.path());
    std::fs::write(&detail, r#"{"a":"a later writer"}"#).unwrap();
    let (file, held) = beside(d.path(), "run-1#1");
    assert!(held, "the run's own record waits in its intent");
    assert_eq!(file, path);
    assert_eq!(details(d.path()), 1, "nothing filed beside it");
    assert!(indexed(d.path()).is_empty());
    let (_, other) = beside(d.path(), "run-1#2");
    assert!(!other, "another run's intent holds nothing back");
    // The remedy the conflict names: the detail moved aside, the next write lands the intent.
    std::fs::rename(&detail, detail.with_extension("aside")).unwrap();
    let (file, held) = beside(d.path(), "run-1#1");
    assert!(held);
    assert_eq!(file, detail);
    assert!(indexed(d.path()).contains(r#""filingId":"run-1#1""#));
}
