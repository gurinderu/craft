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
    keep(std::path::Path::new("/nowhere"), &mut r, &before);
    keep(std::path::Path::new("/nowhere"), &mut r, &before);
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
    keep(std::path::Path::new("/nowhere"), &mut r, &before);
    assert!(!r.read.entries[0].complete);
    r.tasks[0].state = TaskState::Answered;
    keep(std::path::Path::new("/nowhere"), &mut r, &before);
    assert_eq!(r.read.entries.len(), 1, "{:?}", r.read.entries);
    assert!(r.read.entries[0].complete, "the resume's answer stands");
}

#[test]
fn each_read_file_carries_the_digest_of_the_memory_records_over_it() {
    let mut r = run();
    r.context.memory = serde_json::from_value(json!({"records": [
        {"id": "m1", "kind": "question", "title": "t", "reason": "r", "scope": "b.rs", "when": "2026-12-01", "lens": "errors", "files": ["b.rs"]}
    ]}))
    .unwrap();
    let decision = |id: &str, store: &str, scope: &str| crate::memory::PriorDecision {
        id: id.into(),
        stores: vec![store.into()],
        kind: crate::memory::RecordKind::Rule,
        title: "t".into(),
        scope: scope.into(),
        when: "2026-12-01".into(),
        lens: "errors".into(),
        deferred: true,
        ..crate::memory::PriorDecision::default()
    };
    // `m1` passed by the launcher under its store id, `m2` recalled over no file read.
    r.memory.decisions = vec![decision("m1", "#9", "b.rs"), decision("m2", "#8", "d.rs")];
    r.memory.passed = Some(
        json!([{"id": "m1", "kind": "rule", "title": "t", "body": "b", "scope": "b.rs", "status": "active", "links": ["store: #9"]}]),
    );
    r.tasks = vec![lens("a", None, TaskState::Answered)];
    keep(std::path::Path::new("/nowhere"), &mut r, &["a".to_owned()]);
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
    let held = &r.read.entries[0].files[1].records;
    let text = held.first().map(|h| h.text.clone()).unwrap_or_default();
    assert_eq!(text.len(), 64, "the digest of its text");
    let m1 = crate::read::Held {
        id: "m1".into(),
        stores: vec!["#9".into()],
        when: "2026-12-01".into(),
        kind: "rule".into(),
        scope: "b.rs".into(),
        lens: "errors".into(),
        deferred: true,
        text,
        passed: true,
    };
    assert_eq!(held, std::slice::from_ref(&m1));
    let all = crate::read::filed(&r).0.memory.unwrap();
    let kept: Vec<(&str, bool)> = all.iter().map(|h| (h.label(), h.passed)).collect();
    assert_eq!(
        kept,
        [("#9", true), ("#8", false)],
        "the round's whole memory"
    );
    assert!(r.read.entries[0].files[0].records.is_empty());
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
    r.chain.started_at_ms = 1_797_206_400_000;
    let (read, note) = filed(&r);
    assert_eq!(read.at, "2026-12-14", "the day the round started");
    assert!(
        note.is_some_and(|n| n.contains("names no head")),
        "a run with no head names no blob"
    );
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

/// An attempt line of task `id` that came back `got`, said answered by `models`.
fn attempt(id: &str, got: &str, models: &[&str]) -> craft_step::ledger::Line {
    serde_json::from_value(json!({"type": "attempt", "id": id, "label": id,
        "backend": "opencode", "tier": "sonnet", "models": models, "got": got}))
    .unwrap()
}

#[test]
fn a_read_names_the_models_only_of_the_one_attempt_whose_answer_it_took() {
    let dir = tempfile::tempdir().unwrap();
    let lines = [
        attempt("a", "answered", &["m2", "m1", "m1"]),
        attempt("a", "gone", &["m9"]),
        attempt("b", "unanswered", &["m3"]),
        // Answered twice before it settled: which answer was taken is not known.
        attempt("c", "answered", &["m1"]),
        attempt("c", "answered", &["m2"]),
    ];
    craft_step::ledger::append(dir.path(), &lines).unwrap();
    let mut r = run();
    r.tasks = ["a", "b", "c"]
        .map(|id| lens(id, None, TaskState::Answered))
        .into();
    let ids: Vec<String> = ["a", "b", "c"].map(str::to_owned).into();
    keep(dir.path(), &mut r, &ids);
    let by: Vec<&[String]> = r
        .read
        .entries
        .iter()
        .map(|e| e.answered.as_ref().map_or(&[][..], |a| a.models.as_slice()))
        .collect();
    let none: &[String] = &[];
    assert_eq!(by, [&["m1".to_owned(), "m2".to_owned()][..], none, none]);
}

#[test]
fn a_task_asked_again_is_answered_only_by_an_attempt_since_its_last_ask() {
    let dir = tempfile::tempdir().unwrap();
    // A first submit refuses both answers, each a line the ledger holds: both asked again.
    craft_step::ledger::append(
        dir.path(),
        &[
            attempt("d", "answered", &["m1"]),
            attempt("e", "answered", &["m1"]),
        ],
    )
    .unwrap();
    let mut r = run();
    r.tasks = ["d", "e"]
        .map(|id| lens(id, None, TaskState::Pending))
        .into();
    let ids: Vec<String> = ["d", "e"].map(str::to_owned).into();
    keep(dir.path(), &mut r, &ids);
    assert_eq!(
        r.read.asked.get("d"),
        Some(&crate::read::Asked::Answered(1)),
        "{:?}",
        r.read.asked
    );
    // A stop held them, their retries cleared; on the resume e's attempt line lands, d's never.
    craft_step::ledger::append(dir.path(), &[attempt("e", "answered", &["m2"])]).unwrap();
    for t in &mut r.tasks {
        t.state = TaskState::Answered;
        t.retries = 0;
    }
    keep(dir.path(), &mut r, &ids);
    let by: Vec<(&str, &[String])> = r
        .read
        .entries
        .iter()
        .map(|e| {
            (
                e.task.as_str(),
                e.answered.as_ref().map_or(&[][..], |a| a.models.as_slice()),
            )
        })
        .collect();
    assert_eq!(by, [("d", &[][..]), ("e", &["m2".to_owned()][..])]);
    assert!(
        r.read.asked.is_empty(),
        "nothing left pending: {:?}",
        r.read.asked
    );
}

#[test]
fn a_failed_task_a_stop_may_hold_and_an_unread_ledger_leave_no_attempt_to_credit() {
    let dir = tempfile::tempdir().unwrap();
    craft_step::ledger::append(dir.path(), &[attempt("f", "answered", &["m1"])]).unwrap();
    let mut r = run();
    r.tasks = vec![
        lens("f", None, TaskState::Failed),
        lens("g", None, TaskState::Pending),
    ];
    let ids: Vec<String> = ["f", "g"].map(str::to_owned).into();
    keep(dir.path(), &mut r, &ids);
    assert_eq!(
        r.read.asked.get("f"),
        Some(&crate::read::Asked::Answered(1)),
        "a failed task is counted: {:?}",
        r.read.asked
    );
    // The stop holds it; the resume's answer is taken but its line never lands.
    r.tasks[0].state = TaskState::Answered;
    keep(dir.path(), &mut r, &["f".to_owned()]);
    let f = r.read.entries.iter().rfind(|e| e.task == "f").unwrap();
    assert!(f.answered.is_none(), "{f:?}");
    // A line that does not read: nothing is known, and what is left open is never credited.
    let torn = format!(
        "{}{{\"type\": \"attempt\", \"id\n",
        std::fs::read_to_string(craft_step::ledger::file(dir.path())).unwrap()
    );
    std::fs::write(craft_step::ledger::file(dir.path()), torn).unwrap();
    keep(dir.path(), &mut r, &["g".to_owned()]);
    assert_eq!(
        r.read.asked.get("g"),
        Some(&crate::read::Asked::Unknown),
        "{:?}",
        r.read.asked
    );
    // Read whole again, the ledger holds one answered line of g: what it held before is unknown,
    // so that line is not taken to be the answer g settles with.
    let whole = [
        attempt("f", "answered", &["m1"]),
        attempt("g", "answered", &["m2"]),
    ];
    std::fs::remove_file(craft_step::ledger::file(dir.path())).unwrap();
    craft_step::ledger::append(dir.path(), &whole).unwrap();
    r.tasks[1].state = TaskState::Answered;
    keep(dir.path(), &mut r, &["g".to_owned()]);
    let g = r.read.entries.iter().rfind(|e| e.task == "g").unwrap();
    assert!(g.answered.is_none(), "{g:?}");
}

#[test]
fn a_lens_that_left_lines_of_its_consumers_list_unmarked_did_not_read_completely() {
    let mut r = run();
    let mut left = lens("a", None, TaskState::Answered);
    left.marks.consumers = vec!["src/c.rs:3".into()];
    left.marks.unmarked = vec!["src/c.rs:3".into()];
    let mut marked = lens("b", None, TaskState::Answered);
    marked.marks.consumers = vec!["src/c.rs:3".into()];
    r.tasks = vec![left, marked];
    keep(
        std::path::Path::new("/nowhere"),
        &mut r,
        &["a".to_owned(), "b".to_owned()],
    );
    let complete: Vec<(&str, bool)> = r
        .read
        .entries
        .iter()
        .map(|e| (e.task.as_str(), e.complete))
        .collect();
    assert_eq!(complete, [("a", false), ("b", true)]);
}

/// A settled `errors` task over the Rust and general profiles at once, its run's consumers list
/// capped at `capped`: what each member's entry says it was briefed by.
fn merged_briefs(capped: usize) -> Vec<(String, String)> {
    let mut r = run();
    let mut general = r.tracks[0].clone();
    general.profile = "general".into();
    r.tracks.push(general);
    r.context.consumers.capped = capped;
    let mut t = lens("m", None, TaskState::Answered);
    t.kind = TaskKind::Lens {
        profile: "rust".into(),
        lens: "errors".into(),
        round: 1,
        slice: None,
        with: vec!["general".into()],
    };
    r.tasks = vec![t];
    keep(std::path::Path::new("/nowhere"), &mut r, &["m".to_owned()]);
    r.read
        .entries
        .iter()
        .map(|e| (e.profile.clone(), e.brief.clone()))
        .collect()
}

#[test]
fn every_member_of_a_merged_task_is_briefed_by_the_one_prompt_it_read() {
    let one = merged_briefs(0);
    let profiles: Vec<&str> = one.iter().map(|(p, _)| p.as_str()).collect();
    assert_eq!(profiles, ["rust", "general"]);
    assert_eq!(one[0].1.len(), 64, "{one:?}");
    assert_eq!(one[0].1, one[1].1, "one prompt, one brief");
    let other = merged_briefs(3);
    assert_ne!(
        one[1].1, other[1].1,
        "the general member read the consumers block its Rust member brought"
    );
}

#[test]
fn a_filed_read_says_why_its_recall_did_not_read_the_store() {
    let mut r = run();
    assert_eq!(
        crate::read::filed(&r).0.memory_unread,
        "",
        "read whole, or none asked"
    );
    r.memory.source.recall_died = Some("the recall agent died".into());
    assert_eq!(
        crate::read::filed(&r).0.memory_unread,
        "the recall agent died"
    );
    r.memory.source.recall_died = None;
    r.memory.source.pinned_unavailable = Some("pinned backend unavailable".into());
    assert_eq!(
        crate::read::filed(&r).0.memory_unread,
        "pinned backend unavailable"
    );
}
