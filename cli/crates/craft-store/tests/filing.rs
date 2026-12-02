//! Rust publication and recovery, retained from the retired interop suite (#551 in @nick/craft).
#![expect(clippy::unwrap_used, reason = "integration fixtures fail loudly")]
use craft_store::{
    finalize::{Asked, Said, finalize},
    git::GitId,
    js::{Js, Obj},
    write::{Writing, write_record},
};
use std::path::{Path, PathBuf};

fn raw() -> Obj {
    Obj::new()
        .with("kind", Js::str("workflow"))
        .with("name", Js::str("review"))
        .with("verdict", Js::str("Approve"))
}

fn writing(store: &Path) -> Writing {
    Writing {
        store: store.into(),
        project: "/p".into(),
        workdir: store.into(),
        session: String::new(),
        git_id: GitId::default(),
        observe: false,
        craft_commit: None,
        now: 0,
    }
}

fn detail_count(store: &Path) -> usize {
    std::fs::read_dir(store)
        .unwrap()
        .map(Result::unwrap)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
        .count()
}

#[test]
fn rust_replays_failed_index_and_proof_twice() {
    for blocked in ["index.jsonl", ".finalize-proofs"] {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join(".partial/run");
        std::fs::create_dir_all(&dir).unwrap();
        if blocked == "index.jsonl" {
            std::fs::create_dir(d.path().join(blocked)).unwrap();
        } else {
            std::fs::write(d.path().join(blocked), "blocked").unwrap();
        }
        let w = writing(d.path());
        assert!(
            finalize(
                &raw(),
                &w,
                Asked {
                    dir: dir.to_str().unwrap(),
                    ..Asked::default()
                },
                &mut Said::default()
            )
            .is_err()
        );
        assert_eq!(detail_count(d.path()), 1);
        if blocked == "index.jsonl" {
            std::fs::remove_dir(d.path().join(blocked)).unwrap();
        } else {
            std::fs::remove_file(d.path().join(blocked)).unwrap();
        }
        for _ in 0..2 {
            let mut said = Said::default();
            finalize(
                &raw(),
                &w,
                Asked {
                    dir: dir.to_str().unwrap(),
                    retry: true,
                    ..Asked::default()
                },
                &mut said,
            )
            .unwrap();
            assert!(
                said.out.iter().any(|s| s.starts_with("already filed")),
                "{said:?}"
            );
        }
        assert_eq!(detail_count(d.path()), 1);
        assert_eq!(
            std::fs::read_to_string(d.path().join("index.jsonl"))
                .unwrap()
                .lines()
                .count(),
            1
        );
    }
}

#[test]
fn repeating_an_identity_returns_the_original_record_and_keeps_its_bytes() {
    let d = tempfile::tempdir().unwrap();
    let w = writing(d.path());
    let mut input = raw().with("filingId", Js::str("run-1#1"));
    let (file, first) = write_record(&input, &w, &GitId::default(), None).unwrap();
    let bytes = std::fs::read(&file).unwrap();
    input.set("verdict", Js::str("Block"));
    let (again, returned) = write_record(&input, &w, &GitId::default(), None).unwrap();
    assert_eq!(again, file);
    assert_eq!(returned, first);
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert_eq!(detail_count(d.path()), 1);
    assert_eq!(
        std::fs::read_to_string(d.path().join("index.jsonl"))
            .unwrap()
            .lines()
            .count(),
        1
    );
}

#[test]
fn identical_genuine_filings_are_distinct_and_the_name_bound_refuses() {
    let d = tempfile::tempdir().unwrap();
    let w = writing(d.path());
    let mut files = std::collections::HashSet::new();
    for _ in 0..60 {
        files.insert(write_record(&raw(), &w, &GitId::default(), None).unwrap().0);
    }
    assert_eq!(files.len(), 60);
    let error = write_record(&raw(), &w, &GitId::default(), None).unwrap_err();
    assert!(error.to_string().contains("60 consecutive stamps"));
    assert_eq!(detail_count(d.path()), 60);
}

fn retained_conflict(store: &Path, foreign: &str) -> (PathBuf, PathBuf, Obj) {
    let w = writing(store);
    let (file, _) = write_record(&raw(), &w, &GitId::default(), None).unwrap();
    let index = store.join("index.jsonl");
    std::fs::remove_file(&index).unwrap();
    std::fs::create_dir(&index).unwrap();
    let mut changed = raw();
    changed.set("verdict", Js::str("Block"));
    write_record(&changed, &w, &GitId::default(), Some(&file)).unwrap_err();
    std::fs::write(&file, foreign).unwrap();
    std::fs::remove_dir(&index).unwrap();
    let intent = store
        .join(".filing-intents")
        .join(file.file_name().unwrap());
    (file, intent, changed)
}

#[test]
fn replacement_replay_never_overwrites_a_newer_detail() {
    let d = tempfile::tempdir().unwrap();
    let foreign = r#"{"ts":"1970-01-01T00-00-00Z","kind":"workflow","name":"review","a":"later"}"#;
    let (file, intent, changed) = retained_conflict(d.path(), foreign);
    let error =
        write_record(&changed, &writing(d.path()), &GitId::default(), Some(&file)).unwrap_err();
    assert!(error.to_string().contains("filing conflict"), "{error}");
    assert!(
        error.to_string().contains(&intent.display().to_string()),
        "{error}"
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), foreign);
    assert!(intent.exists());
    assert!(!d.path().join("index.jsonl").exists());
}

#[test]
fn the_named_remedy_keeps_the_record_and_completes_the_intent() {
    let d = tempfile::tempdir().unwrap();
    let (file, intent, changed) = retained_conflict(
        d.path(),
        r#"{"ts":"1970-01-01T00-00-00Z","kind":"workflow","name":"review","a":"later"}"#,
    );
    let w = writing(d.path());
    let error = write_record(&changed, &w, &GitId::default(), Some(&file)).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("jq -j .record <intent> > <detail>"),
        "{error}"
    );
    std::fs::rename(&file, file.with_extension("aside")).unwrap();
    let held: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&intent).unwrap()).unwrap();
    let record = held["record"].as_str().unwrap();
    std::fs::write(&file, record).unwrap();
    write_record(&raw(), &w, &GitId::default(), None).unwrap();
    assert!(!intent.exists());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), record);
    let index = std::fs::read_to_string(d.path().join("index.jsonl")).unwrap();
    assert!(index.contains(r#""verdict":"Block""#), "{index}");
}

#[test]
fn a_retained_conflict_never_blocks_a_write_to_another_detail() {
    let d = tempfile::tempdir().unwrap();
    let foreign = r#"{"a":"later writer"}"#;
    let (file, intent, _) = retained_conflict(d.path(), foreign);
    let w = writing(d.path());
    let (other, _) = write_record(&raw(), &w, &GitId::default(), None).unwrap();
    assert_ne!(other, file);
    let mut said = Said::default();
    finalize(&raw(), &w, Asked::default(), &mut said).unwrap();
    let warned = said.err.join("\n");
    assert!(warned.contains("filing conflict"), "{warned}");
    assert!(warned.contains(&intent.display().to_string()), "{warned}");
    assert!(warned.contains("delete the intent"), "{warned}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), foreign);
    assert!(intent.exists());
    assert_eq!(detail_count(d.path()), 3);
    assert_eq!(
        std::fs::read_to_string(d.path().join("index.jsonl"))
            .unwrap()
            .lines()
            .count(),
        2
    );
}
