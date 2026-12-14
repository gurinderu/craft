use craft_step::Model;
use serde_json::json;

use super::{Read, ReadEntry, ReadFile, filed, keep, memory_digest};
use crate::chain::RoundRecord;
use crate::state::{RunState, STATE_VERSION, Task, TaskKind, TaskState};

/// A run whose rust part is three files, cut into two directory slices.
fn run() -> RunState {
    serde_json::from_value(json!({
        "version": STATE_VERSION,
        "context": {"repo": "/nowhere", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": "1.0.0"},
        "diff": {"base": "origin/main", "mergeBase": "abc", "head": "", "dirty": false,
                 "files": ["a.rs", "b.rs", "c.rs"], "stat": "", "log": ""},
        "tracks": [{"profile": "rust", "files": ["a.rs", "b.rs", "c.rs"],
                    "plan": {"sizeBucket": "small", "lenses": ["errors"], "maxRounds": 1, "verifyVotes": 1,
                             "isLibrary": false, "securitySensitive": false, "intent": "", "spec": "",
                             "churn": [], "repoRules": [], "surfaceDropped": [], "lightSkipped": ["intent"]}}],
        "uncovered": [], "light": false, "phase": "lenses", "tasks": [],
        "rounds": {"round": 1, "pool": [], "yields": [], "expected": ["rust:errors :: s1"], "returned": [], "failures": {}},
        "findings": [], "settled": [], "notes": [], "notRun": ["x"], "capped": ["y"],
        "units": {"directory": {"rust": [
            {"key": "s0", "files": ["a.rs"]},
            {"key": "s1", "files": ["b.rs", "c.rs"]}
        ]}}
    }))
    .unwrap()
}

fn lens(id: &str, slice: Option<&str>, state: TaskState) -> Task {
    let kind = TaskKind::Lens {
        profile: "rust".into(),
        lens: "errors".into(),
        round: 1,
        slice: slice.map(str::to_owned),
        with: Vec::new(),
    };
    let mut t = Task::new(
        id.into(),
        id.into(),
        "p".into(),
        Model::Sonnet,
        json!({}),
        kind,
    );
    t.state = state;
    t
}

#[test]
fn a_settled_lens_task_is_kept_once_with_its_slice_s_files_brief_and_model() {
    let mut r = run();
    r.tasks = vec![
        lens("a", Some("s1"), TaskState::Answered),
        lens("b", None, TaskState::Failed),
        lens("c", None, TaskState::Pending),
    ];
    let before = vec!["a".to_owned(), "b".to_owned(), "c".to_owned()];
    keep(&mut r, &before);
    keep(&mut r, &before);
    assert_eq!(
        r.read.entries.len(),
        2,
        "each settled task once: {:?}",
        r.read.entries
    );
    let a = &r.read.entries[0];
    let paths: Vec<&str> = a.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        (paths, a.slice.as_str(), a.model.as_str(), a.complete),
        (vec!["b.rs", "c.rs"], "s1", "sonnet", true)
    );
    assert_eq!(a.brief.len(), 64);
    let b = &r.read.entries[1];
    assert_eq!(
        (b.files.len(), b.complete),
        (3, false),
        "a failed task read nothing whole"
    );
}

#[test]
fn a_task_a_stop_put_back_and_a_resume_answered_is_read_as_it_ended() {
    let mut r = run();
    r.tasks = vec![lens("a", None, TaskState::Failed)];
    let before = vec!["a".to_owned()];
    keep(&mut r, &before);
    assert!(!r.read.entries[0].complete);
    r.tasks[0].state = TaskState::Answered;
    keep(&mut r, &before);
    assert_eq!(r.read.entries.len(), 1, "{:?}", r.read.entries);
    assert!(r.read.entries[0].complete, "the resume's answer stands");
}

#[test]
fn each_read_file_carries_the_digest_of_the_memory_records_over_it() {
    let mut r = run();
    r.context.memory = serde_json::from_value(json!({"records": [
        {"id": "m1", "kind": "decision", "title": "t", "reason": "r", "scope": "b.rs", "files": ["b.rs"]}
    ]}))
    .unwrap();
    r.tasks = vec![lens("a", None, TaskState::Answered)];
    keep(&mut r, &["a".to_owned()]);
    let memory: Vec<(&str, bool)> = r.read.entries[0]
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.memory.is_empty()))
        .collect();
    assert_eq!(memory, [("a.rs", true), ("b.rs", false), ("c.rs", true)]);
    assert_eq!(
        r.read.entries[0].files[1].memory,
        memory_digest(&r.context.memory, "b.rs")
    );
}

#[test]
fn the_brief_digest_moves_with_craft_s_version_and_the_lens() {
    let p = crate::profile::Profile::load("rust").unwrap();
    let d = |lens: &str, v: &str| super::brief_digest(&p, lens, v);
    assert_eq!(d("errors", "1"), d("errors", "1"));
    assert_ne!(d("errors", "1"), d("errors", "2"));
    assert_ne!(d("errors", "1"), d("tests", "1"));
    assert_eq!(d("no-such-lens", "1"), "");
}

#[test]
fn a_judging_lens_is_briefed_by_its_template_and_negative_space_by_its_own() {
    use sha2::{Digest, Sha256};
    let p = crate::profile::Profile::load("general").unwrap();
    let want = |lens: &str, template: &str| {
        let spec = p.lens(lens).unwrap();
        let t = crate::content::text(template).unwrap();
        let briefed = json!([t, spec.brief_text().unwrap(), p.rubric_of(lens), "1"]);
        let digest = Sha256::digest(briefed.to_string().as_bytes());
        digest
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    };
    assert_eq!(
        super::brief_digest(&p, "errors", "1"),
        want("errors", "lens")
    );
    assert_eq!(
        super::brief_digest(&p, "negative-space", "1"),
        want("negative-space", "lens-negative-space")
    );
}

#[test]
fn the_memory_digest_names_only_the_records_over_the_file() {
    let slot: crate::memory::Slot = serde_json::from_value(json!({"records": [
        {"id": "m1", "kind": "decision", "title": "t", "reason": "r", "scope": "src", "files": ["src/a.rs"]}
    ]}))
    .unwrap();
    assert_eq!(memory_digest(&slot, "src/b.rs"), "");
    let a = memory_digest(&slot, "src/a.rs");
    assert_eq!(a.len(), 64);
    let mut moved = slot;
    moved.records[0].reason = "another".into();
    assert_ne!(memory_digest(&moved, "src/a.rs"), a);
}

#[test]
fn a_filed_read_clears_complete_for_a_hole_and_names_the_round_s_gaps() {
    let mut r = run();
    r.read.entries = vec![
        ReadEntry {
            profile: "rust".into(),
            lens: "errors".into(),
            slice: "s1".into(),
            files: vec![ReadFile {
                path: "b.rs".into(),
                ..ReadFile::default()
            }],
            complete: true,
            ..ReadEntry::default()
        },
        ReadEntry {
            profile: "rust".into(),
            lens: "errors".into(),
            slice: "s0".into(),
            complete: true,
            ..ReadEntry::default()
        },
    ];
    let read = filed(&r);
    assert!(!read.entries[0].complete, "its dispatch never returned");
    assert!(read.entries[1].complete);
    assert_eq!(read.holes.len(), 1, "{:?}", read.holes);
    assert_eq!(read.light_skipped, ["rust:intent"]);
    assert_eq!(
        (read.not_run.as_slice(), read.capped.as_slice()),
        (&["x".to_owned()][..], &["y".to_owned()][..])
    );
    assert_eq!(read.since, "abc");
}

/// The round record's shape before the read.
#[derive(serde::Deserialize)]
#[expect(dead_code, reason = "only that it parses matters")]
struct Old {
    version: u32,
    head: String,
    round: u32,
    ledger: Vec<crate::ledger::LedgerRow>,
}

#[test]
fn a_round_record_with_a_read_loads_old_and_new_and_one_without_loads_with_none() {
    let mut rec = crate::chain::record("/r", "b", "h", 2, Vec::new());
    rec.read = Some(Read {
        head: "h".into(),
        entries: vec![ReadEntry::default()],
        ..Read::default()
    });
    let text = serde_json::to_string(&rec).unwrap();
    let back: RoundRecord = serde_json::from_str(&text).unwrap();
    assert_eq!(back, rec);
    // Its readers take a record carrying one.
    let old: Old = serde_json::from_str(&text).unwrap();
    assert_eq!(old.round, 2);
    let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
    v.as_object_mut().unwrap().remove("read");
    let without: RoundRecord = serde_json::from_value(v).unwrap();
    assert_eq!(without.read, None);
}
