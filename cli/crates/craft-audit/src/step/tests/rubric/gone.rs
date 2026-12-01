//! A resume onto a moved installation that can no longer render a pending task — its dimension,
//! profile or lens gone — never hands it out with its old prompt, which names the old root: the
//! task fails with a degraded note naming it and why, and the run goes on to its end.

use serde_json::Value;

use super::moved::{handed, moved, opened};
use super::root::installation;
use super::*;
use crate::AuditError;
use crate::kind::AuditKind;
use crate::step::submit;
use crate::step::tests::{RESUME, Scratch};

mod profile;
mod unread;

/// A run over `tool.py` started on a copy of the installation, its dimensions on, the first
/// pending task `pick` takes renamed by `rename` — as a run started under another craft holds it —:
/// the renamed task's id.
fn renamed(
    s: &Scratch,
    w: &Fake,
    pick: fn(&AuditKind) -> bool,
    rename: fn(&mut AuditKind),
) -> String {
    let (_old, old_root) = installation();
    opened(s, &old_root, w);
    let mut state = crate::state::load(&s.run).unwrap();
    let task = state.tasks.iter_mut().find(|t| pick(&t.kind)).unwrap();
    let was = task.kind.clone();
    rename(&mut task.kind);
    let id = task.id.clone();
    if let (AuditKind::Dimension { name: was }, AuditKind::Dimension { name }) = (was, &task.kind) {
        let d = state.dimensions.as_mut().unwrap();
        let at = d.selected.iter_mut().find(|n| **n == was).unwrap();
        name.clone_into(at);
    }
    crate::state::save(&s.run, &state).unwrap();
    id
}

/// The renamed task `id` resumed onto the checkout's installation: not handed out, failed, a
/// degraded note naming it and `why`; the run then answered clean to its end.
fn resumed_without(s: &Scratch, w: &Fake, id: &str, why: &str) -> Value {
    let (_, step) = moved(s, w);
    let out = handed(&step);
    assert!(!out.is_empty(), "{step}");
    assert!(out.iter().all(|(t, _)| t != id), "{id} handed out: {step}");
    let note = format!("{id}: {}{why}", crate::prompts::root::UNRENDERED);
    assert!(step["degraded"].to_string().contains(&note), "{step}");
    let state = crate::state::load(&s.run).unwrap();
    let task = state.tasks.iter().find(|t| t.id == id).unwrap();
    assert_eq!(task.state, craft_step::TaskState::Failed);
    for id in ids(&step) {
        let mut a = found(&[]);
        if id.starts_with("dimension-") {
            a["evidence"] = json!("Evidence: inspected the project");
        }
        answer(&s.run, &id, &a);
    }
    let done = next(&s.run, w, &Said::default());
    assert_eq!(done["done"], true, "{done}");
    done
}

#[test]
fn a_pending_dimension_this_craft_no_longer_ships_fails_and_its_dimension_is_not_run() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let id = renamed(
        &s,
        &w,
        |k| matches!(k, AuditKind::Dimension { .. }),
        |k| {
            *k = AuditKind::Dimension {
                name: "retired".into(),
            }
        },
    );
    let done = resumed_without(&s, &w, &id, "this craft ships no dimension `retired`");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert_eq!(done["verdict"], "Warning", "{done}");
    let line =
        "retired: NOT RUN (this craft ships no dimension `retired`, so it cannot hand it out)";
    assert!(report.contains(line), "{report}");
    // A resume of the finished run neither hands it out nor fails on it.
    let again = submit(&s.run, None, &RESUME, &w);
    assert!(matches!(again, Err(AuditError::Done(_))), "{again:?}");
}

#[test]
fn a_pending_lens_this_craft_no_longer_holds_fails_and_the_run_goes_on() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    // Beside the lenses this craft runs, one only the craft that started the run shipped.
    let (_old, old_root) = installation();
    opened(&s, &old_root, &w);
    let mut state = crate::state::load(&s.run).unwrap();
    let lens = state.tasks.iter().find(|t| t.id.starts_with("lens-"));
    let mut task = lens.unwrap().clone();
    task.id = "lens-1-general-retired-0".into();
    task.kind = AuditKind::Lens {
        profile: "general".into(),
        lens: "retired".into(),
        batch: 0,
    };
    let id = task.id.clone();
    state.tasks.push(task);
    crate::state::save(&s.run, &state).unwrap();
    let why = "this craft's profile `general` has no lens `retired`";
    let done = resumed_without(&s, &w, &id, why);
    let state = crate::state::load(&s.run).unwrap();
    assert_eq!(state.phase, crate::state::Phase::Done);
    // Named NOT RUN in the report and the record, its file not counted read, an Approve held.
    assert_eq!(done["verdict"], "Warning", "{done}");
    assert!(done.get("resume").is_none(), "{done}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    let line = format!("- Lenses of general NOT RUN ({why}, so no resume runs them): retired;");
    assert!(report.contains(&line), "{report}");
    assert!(report.contains("- Files: 0 of 1 read"), "{report}");
    let record = std::fs::read_to_string(crate::step::record_path(&s.run)).unwrap();
    assert!(
        record.contains("\"audit:lens-gone:general:retired\""),
        "{record}"
    );
}
