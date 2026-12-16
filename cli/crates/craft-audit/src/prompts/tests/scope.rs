//! The note on a rubric's session sections rides only on a lens handed a rubric skill's file.

use craft_step::Model;

use super::ctx;
use crate::kind::AuditKind;
use crate::prompts::{lens_schema, written};
use crate::state::Task;

/// A lens whose prompt names no skill is handed no skill file, so no note on what of a rubric is
/// not its own: there is no rubric to scope.
#[test]
fn a_lens_handed_no_skill_file_is_told_nothing_of_a_rubric() {
    let kind = AuditKind::Lens {
        profile: "general".into(),
        lens: "errors".into(),
        batch: 0,
    };
    let task = Task::new(
        "l".into(),
        "l".into(),
        "Judge the error handling of the files below.".into(),
        Model::Opus,
        lens_schema().unwrap(),
        kind,
    );
    let w = written(&ctx(None), &task).unwrap();
    assert!(w.starts_with("Judge the error handling"), "{w}");
    assert!(!w.contains("SKILL FILES:"), "{w}");
    assert!(!w.contains("RUBRIC SCOPE"), "{w}");
}
