//! The craft installation's root: unknown, no agent is handed out; moved, a resume binds against
//! the one its invocation names.

use std::path::{Path, PathBuf};

use super::*;
use crate::step::tests::RESUME;

const UNKNOWN: &str = "craft installation root is unknown";

/// A copy of the checkout's skills, an installation the test may delete.
pub(super) fn installation() -> (tempfile::TempDir, String) {
    fn copy(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let at = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy(&entry.path(), &at);
            } else {
                std::fs::copy(entry.path(), at).unwrap();
            }
        }
    }
    let d = tempfile::tempdir().unwrap();
    let checkout = PathBuf::from(format!("{}/../../..", env!("CARGO_MANIFEST_DIR")));
    copy(&checkout.join("skills"), &d.path().join("skills"));
    let root = d.path().display().to_string();
    (d, root)
}

fn notes(step: &serde_json::Value) -> String {
    step["notes"].to_string()
}

#[test]
fn an_unknown_root_hands_out_no_agent_and_ends_incomplete_saying_how_to_give_it() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let mut a = args(None);
    a.craft_root = None;
    let step = open(&s, a, &w);
    assert!(ids(&step).is_empty(), "{step}");
    assert_eq!(step["verdict"], "INCOMPLETE", "{step}");
    assert!(notes(&step).contains(UNKNOWN), "{step}");
    assert!(notes(&step).contains("--craft-root"), "{step}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(report.contains(UNKNOWN), "{report}");
    assert!(report.contains("--craft-root"), "{report}");
    assert_eq!(w.calls.borrow()[0]["record"]["verdict"], "INCOMPLETE");
    let again = next(&s.run, &w, &RESUME);
    assert!(ids(&again).is_empty(), "{again}");
    assert_eq!(again["verdict"], "INCOMPLETE", "{again}");
    assert!(notes(&again).contains(UNKNOWN), "{again}");
    assert!(crate::state::load(&s.run).unwrap().tasks.is_empty());
}

#[test]
fn a_started_root_holding_no_skills_hands_out_no_agent_and_the_report_says_so() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let empty = tempfile::tempdir().unwrap();
    let mut a = args(None);
    a.craft_root = Some(empty.path().display().to_string());
    let step = open(&s, a, &w);
    assert!(ids(&step).is_empty(), "{step}");
    assert_eq!(step["verdict"], "INCOMPLETE", "{step}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(report.contains(UNKNOWN), "{report}");
}

/// The developer plugin's root: skills, none of the review's.
fn developer() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    let skill = d.path().join("skills/rust-unsafe");
    std::fs::create_dir_all(&skill).unwrap();
    std::fs::write(skill.join("SKILL.md"), "how to write it").unwrap();
    d
}

#[test]
fn a_root_holding_only_a_developers_skills_hands_out_no_agent_and_says_what_it_lacks() {
    let s = scratch(&["tool.py"]);
    let developer = developer();
    let mut a = args(None);
    a.craft_root = Some(developer.path().display().to_string());
    let step = open(&s, a, &Fake::default());
    assert!(ids(&step).is_empty(), "{step}");
    assert_eq!(step["verdict"], "INCOMPLETE", "{step}");
    assert!(
        notes(&step).contains("holds no `skills/review-rules/SKILL.md`"),
        "{step}"
    );
}

/// A clone made without symlinks, its delivery's `skills` a text file, its real skills beside it:
/// the audit runs over it, each task bound to the real files; without them, no agent is handed out.
#[test]
fn a_clone_without_symlinks_is_an_installation_only_with_its_real_skills() {
    let (d, root) = installation();
    let delivery = d.path().join("integrations/claude-code");
    std::fs::create_dir_all(&delivery).unwrap();
    std::fs::write(delivery.join("skills"), "../../skills").unwrap();
    let start = || {
        let s = scratch(&["tool.py"]);
        let mut a = args(None);
        a.craft_root = Some(delivery.display().to_string());
        let step = open(&s, a, &Fake::default());
        (s, step)
    };
    let (s, step) = start();
    assert!(!ids(&step).is_empty(), "{step}");
    let skills = Path::new(&root).canonicalize().unwrap().join("skills");
    for t in crate::state::load(&s.run).unwrap().tasks {
        assert!(t.marks.rubric_missing.is_empty(), "{:?}", t.marks);
        assert!(!t.marks.rubric_files.is_empty(), "{}", t.id);
        for f in &t.marks.rubric_files {
            assert!(Path::new(f).starts_with(&skills), "{f}");
        }
    }
    std::fs::remove_dir_all(d.path().join("skills")).unwrap();
    let (_s, step) = start();
    assert!(ids(&step).is_empty(), "{step}");
    assert_eq!(step["verdict"], "INCOMPLETE", "{step}");
    assert!(notes(&step).contains(UNKNOWN), "{step}");
}

#[test]
fn an_unknown_root_hands_out_no_verifier_either() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    let tasks = ids(&step);
    answer(&s.run, &tasks[0], &found(&[finding("High", "tool.py")]));
    for id in &tasks[1..] {
        answer(&s.run, id, &found(&[]));
    }
    let mut state = crate::state::load(&s.run).unwrap();
    state.args.craft_root = None;
    crate::state::save(&s.run, &state).unwrap();
    let done = next(&s.run, &w, &Said::default());
    assert!(ids(&done).is_empty(), "{done}");
    assert_eq!(done["verdict"], "INCOMPLETE", "{done}");
    assert!(notes(&done).contains(UNKNOWN), "{done}");
    let state = crate::state::load(&s.run).unwrap();
    assert!(
        !state
            .tasks
            .iter()
            .any(|t| matches!(t.kind, crate::kind::AuditKind::Verify { .. }))
    );
}

#[test]
fn a_saved_root_whose_skills_are_gone_hands_out_no_verifier_and_says_so() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let (old, old_root) = installation();
    let mut a = args(None);
    a.craft_root = Some(old_root);
    let step = open(&s, a, &w);
    let tasks = ids(&step);
    answer(&s.run, &tasks[0], &found(&[finding("High", "tool.py")]));
    for id in &tasks[1..] {
        answer(&s.run, id, &found(&[]));
    }
    std::fs::remove_dir_all(old.path().join("skills")).unwrap();
    let done = next(&s.run, &w, &RESUME);
    assert!(ids(&done).is_empty(), "{done}");
    assert_eq!(done["verdict"], "INCOMPLETE", "{done}");
    assert!(notes(&done).contains(UNKNOWN), "{done}");
    let state = crate::state::load(&s.run).unwrap();
    assert!(
        !state
            .tasks
            .iter()
            .any(|t| matches!(t.kind, crate::kind::AuditKind::Verify { .. }))
    );
}

#[test]
fn a_resume_binds_against_the_root_its_invocation_names_when_the_old_one_is_gone() {
    let s = scratch(&["tool.py", "lib.py"]);
    let w = Fake::default();
    let (old, old_root) = installation();
    let mut a = args(Some(1));
    a.craft_root = Some(old_root);
    let step = open(&s, a, &w);
    clean(&s.run, &step);
    let first = next(&s.run, &w, &Said::default());
    assert_eq!(first["verdict"], "INCOMPLETE", "{first}");
    drop(old);
    let new_root = args(None).craft_root.unwrap();
    let again = next(
        &s.run,
        &w,
        &Said {
            resume: true,
            craft_root: Some(&new_root),
            ..Said::default()
        },
    );
    assert!(!ids(&again).is_empty(), "{again}");
    let state = crate::state::load(&s.run).unwrap();
    assert_eq!(state.args.craft_root.as_deref(), Some(new_root.as_str()));
    let installed = Path::new(&new_root).canonicalize().unwrap();
    for t in state.tasks.iter().filter(|t| t.pending()) {
        assert!(t.marks.rubric_missing.is_empty(), "{:?}", t.marks);
        assert!(
            t.marks
                .rubric_files
                .iter()
                .all(|f| Path::new(f).starts_with(&installed)),
            "{:?}",
            t.marks
        );
    }
    clean(&s.run, &again);
    next(&s.run, &w, &Said::default());
    let state = crate::state::load(&s.run).unwrap();
    assert!(
        state
            .tasks
            .iter()
            .all(|t| !t.error.as_deref().unwrap_or("").contains("rubric")),
        "{:?}",
        state.tasks.iter().map(|t| &t.error).collect::<Vec<_>>()
    );
}

#[test]
fn a_resume_hands_its_pending_tasks_out_again_bound_to_the_moved_root() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let (old, old_root) = installation();
    let mut a = args(None);
    a.craft_root = Some(old_root);
    let step = open(&s, a, &w);
    drop(old);
    let new_root = args(None).craft_root.unwrap();
    let again = next(
        &s.run,
        &w,
        &Said {
            resume: true,
            craft_root: Some(&new_root),
            ..Said::default()
        },
    );
    assert_eq!(ids(&again), ids(&step), "{again}");
    let state = crate::state::load(&s.run).unwrap();
    assert!(
        state
            .tasks
            .iter()
            .all(|t| t.marks.rubric_missing.is_empty()),
        "{:?}",
        state.tasks.iter().map(|t| &t.marks).collect::<Vec<_>>()
    );
    clean(&s.run, &again);
    let done = next(&s.run, &w, &Said::default());
    assert_eq!(done["verdict"], "Approve", "{done}");
}

#[test]
fn a_named_root_holding_no_review_skills_keeps_the_saved_one() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let step = open(&s, args(None), &w);
    let saved = args(None).craft_root;
    for other in [tempfile::tempdir().unwrap(), developer()] {
        let named = other.path().display().to_string();
        let again = next(
            &s.run,
            &w,
            &Said {
                resume: true,
                craft_root: Some(&named),
                ..Said::default()
            },
        );
        assert_eq!(ids(&again), ids(&step), "{again}");
        assert_eq!(crate::state::load(&s.run).unwrap().args.craft_root, saved);
    }
}

#[test]
fn a_run_started_without_its_installation_recalls_once_resumed_with_it() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let mut a = args(None);
    a.craft_root = None;
    a.no_recall = false;
    let step = open(&s, a, &w);
    assert!(ids(&step).is_empty(), "{step}");
    let root = args(None).craft_root.unwrap();
    let again = next(
        &s.run,
        &w,
        &Said {
            resume: true,
            craft_root: Some(&root),
            ..Said::default()
        },
    );
    assert!(!notes(&again).contains(UNKNOWN), "{again}");
    let state = crate::state::load(&s.run).unwrap();
    let recalls = state
        .tasks
        .iter()
        .filter(|t| matches!(t.kind, crate::kind::AuditKind::Recall { .. }))
        .count();
    assert_eq!(recalls, 1, "{again}");
    assert!(state.tasks.iter().any(|t| t.id.starts_with("lens-2-")));
}
