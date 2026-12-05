//! A write bound not to stand beside a record (`unless`) decides under the lock, once the pending
//! intents are replayed: a killed writer's intent lands first and holds the write back by its index
//! row; one retained over a conflicting detail — which lands once that detail is moved aside or
//! gone — holds it back as it stands (realm @nick/craft, #684).
use super::crash::{details, killed_as, raw, writing};
use crate::git::GitId;
use crate::js::Js;
use crate::proof::ProofAt;
use crate::write::{Proof, Stand, write_proven};
use std::path::{Path, PathBuf};

/// The INCOMPLETE record bound not to stand beside `unless`, written straight through the
/// writer — no finalize replaying the intents before it.
fn beside(store: &Path, unless: &str) -> (PathBuf, Stand) {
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
    let (file, _, stand) = write_proven(&stop, &w, &GitId::default(), None, Some(proof)).unwrap();
    (file, stand)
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
    let (file, stand) = beside(d.path(), "run-1#1");
    assert_eq!(stand, Stand::Held);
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
    let (file, stand) = beside(d.path(), "run-1#1");
    let Stand::Waits { own, conflict } = stand else {
        panic!("the run's own record waits in its intent: {stand:?}");
    };
    assert!(
        !own && conflict.contains(&path.display().to_string()),
        "{conflict}"
    );
    assert_eq!(file, path);
    assert_eq!(details(d.path()), 1, "nothing filed beside it");
    assert!(indexed(d.path()).is_empty());
    let (_, other) = beside(d.path(), "run-1#2");
    assert_eq!(
        other,
        Stand::Filed,
        "another run's intent holds nothing back"
    );
    // The remedy the conflict names: the detail moved aside, the next write lands the intent.
    std::fs::rename(&detail, detail.with_extension("aside")).unwrap();
    let (file, stand) = beside(d.path(), "run-1#1");
    assert_eq!(stand, Stand::Held);
    assert_eq!(file, detail);
    assert!(indexed(d.path()).contains(r#""filingId":"run-1#1""#));
}

#[test]
fn a_filing_whose_own_record_waits_in_a_retained_intent_files_no_second_copy_and_says_it_waits() {
    let (d, repo) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    std::fs::create_dir_all(d.path().join(".partial/run")).unwrap();
    killed_as("intent", d.path(), Some("run-1#1"));
    let (path, detail) = intent(d.path());
    std::fs::write(&detail, r#"{"a":"a later writer"}"#).unwrap();
    let env = crate::adapter::Env {
        store: d.path().into(),
        craft_commit: None,
        now: 1_700_000_000_000,
    };
    let text = format!(
        r#"{{"repo":{:?},"session":"","retry":true,"identity":"run-1#1","record":{{"name":"audit","verdict":"Approve"}}}}"#,
        repo.path().display().to_string()
    );
    let req = crate::js::parse(&text).unwrap().as_obj().unwrap().clone();
    let got = crate::ready::record(&req, &env);
    assert_eq!(got.get("ok"), Some(&Js::Bool(false)), "{got:?}");
    assert_eq!(
        got.text("pending").unwrap(),
        path.display().to_string(),
        "{got:?}"
    );
    let reason = got.text("reason").unwrap();
    assert!(
        reason.contains("filing conflict") && reason.contains("jq -j .record"),
        "{reason}"
    );
    assert_eq!(
        details(d.path()),
        1,
        "no second copy beside the waiting one"
    );
    assert!(indexed(d.path()).is_empty());
}

#[test]
fn a_finalize_held_by_a_waiting_record_says_where_it_waits_never_already_filed() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join(".partial/run")).unwrap();
    killed_as("intent", d.path(), Some("run-1#1"));
    let (path, detail) = intent(d.path());
    std::fs::write(&detail, r#"{"a":"a later writer"}"#).unwrap();
    let said = |raw: &crate::js::Obj, unless: Option<&str>| {
        let mut said = crate::finalize::Said::default();
        let asked = crate::finalize::Asked {
            unless,
            ..crate::finalize::Asked::default()
        };
        let done = crate::finalize::finalize(raw, &writing(d.path()), asked, &mut said);
        (done.is_ok(), said)
    };
    let waits = format!("waits in {}", path.display());
    let stop = raw().with(crate::identity::FIELD, Js::str("run-1#1#unfinished-1"));
    let (ok, held) = said(&stop, Some("run-1#1"));
    assert!(ok && held.held, "{held:?}");
    assert_eq!(held.out, std::slice::from_ref(&waits), "{held:?}");
    let own = raw().with(crate::identity::FIELD, Js::str("run-1#1"));
    let (ok, refused) = said(&own, None);
    assert!(!ok && !refused.held, "{refused:?}");
    assert_eq!(refused.out, [waits], "{refused:?}");
    assert_eq!(details(d.path()), 1);
}

#[test]
fn an_intent_is_a_json_file_by_its_name_for_replay_and_lookup_alike() {
    assert!(super::is_intent(Path::new("/s/.filing-intents/a.json")));
    assert!(super::is_intent(Path::new("/s/.filing-intents/.json")));
    assert!(!super::is_intent(Path::new(
        "/s/.filing-intents/a.json.tmp"
    )));
    assert!(!super::is_intent(Path::new("/s/.filing-intents/a")));
}

#[test]
fn a_plain_write_whose_own_record_waits_in_a_retained_intent_is_refused_never_said_written() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join(".partial/run")).unwrap();
    killed_as("intent", d.path(), Some("run-1#1"));
    let (path, detail) = intent(d.path());
    std::fs::write(&detail, r#"{"a":"a later writer"}"#).unwrap();
    let own = raw().with(crate::identity::FIELD, Js::str("run-1#1"));
    let got = crate::write::write_record(&own, &writing(d.path()), &GitId::default(), None);
    let error = got.unwrap_err().to_string();
    assert!(
        error.contains("filing conflict") && error.contains(&path.display().to_string()),
        "{error}"
    );
    assert_eq!(details(d.path()), 1);
    assert!(indexed(d.path()).is_empty());
}

#[test]
fn an_identity_the_index_names_answers_filed_though_an_intent_of_it_waits() {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join(".partial/run")).unwrap();
    killed_as("intent", d.path(), Some("run-1#1"));
    let (_, detail) = intent(d.path());
    std::fs::write(&detail, r#"{"a":"a later writer"}"#).unwrap();
    // The same identity's record already in the index, filed under another name.
    let row =
        r#"{"ts":"2026-12-01T10-00-00Z","kind":"workflow","name":"review","filingId":"run-1#1"}"#;
    let filed = d.path().join("2026-12-01T10-00-00Z-workflow-review.json");
    std::fs::write(&filed, row).unwrap();
    std::fs::write(d.path().join("index.jsonl"), format!("{row}\n")).unwrap();
    let own = raw().with(crate::identity::FIELD, Js::str("run-1#1"));
    let got = crate::write::write_record(&own, &writing(d.path()), &GitId::default(), None);
    assert_eq!(got.unwrap().0, filed, "the index answers before the intent");
    let (file, stand) = beside(d.path(), "run-1#1");
    assert_eq!((file, stand), (filed, Stand::Held), "and so does `unless`");
}

/// A write whose own identity the index names once the lock is had files nothing and is found,
/// not answered as filed now.
#[test]
fn a_write_whose_identity_the_index_names_under_the_lock_is_found() {
    let d = tempfile::tempdir().unwrap();
    let (first, stand) = beside(d.path(), "run-9");
    assert_eq!(stand, Stand::Filed);
    let (again, stand) = beside(d.path(), "run-9");
    assert_eq!((again, stand), (first, Stand::Found));
    assert_eq!(details(d.path()), 1);
}
