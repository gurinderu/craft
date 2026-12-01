//! A run started under a craft that shipped a profile this one does not: its pending lenses and
//! verifiers fail, the lenses are named NOT RUN, the findings no verifier can judge are named
//! unverifiable, each holding an Approve at Warning, and no resume promises or opens a pass for
//! what this craft cannot run.

use serde_json::{Value, json};

use super::super::moved::{handed, moved, opened};
use super::super::root::installation;
use super::super::*;
use crate::AuditError;
use crate::kind::AuditKind;
use crate::step::tests::{RESUME, Scratch};
use crate::step::{record_path, submit};

const WHY: &str = "this craft has no profile `retired`";

/// The run's `general` profile renamed `retired` in its scout and every lens and verifier task, as
/// a run started under a craft that shipped it holds it: the ids of those tasks.
fn retire(s: &Scratch) -> Vec<String> {
    let mut state = crate::state::load(&s.run).unwrap();
    for part in &mut state.scout.parts {
        "retired".clone_into(&mut part.profile);
    }
    let mut ids = Vec::new();
    for t in &mut state.tasks {
        if let AuditKind::Lens { profile, .. } | AuditKind::Verify { profile, .. } = &mut t.kind {
            "retired".clone_into(profile);
            ids.push(t.id.clone());
        }
    }
    crate::state::save(&s.run, &state).unwrap();
    ids
}

/// Every task of `ids` failed, a degraded note in `step` naming it and why.
fn failed(s: &Scratch, step: &Value, ids: &[String]) {
    let state = crate::state::load(&s.run).unwrap();
    for id in ids {
        let note = format!("{id}: {}{WHY}", crate::prompts::root::UNRENDERED);
        assert!(step["degraded"].to_string().contains(&note), "{step}");
        let task = state.tasks.iter().find(|t| t.id == *id).unwrap();
        assert_eq!(task.state, craft_step::TaskState::Failed, "{id}");
    }
}

fn dimension(run: &std::path::Path, id: &str) {
    let a = json!({"lens": "d", "findings": [], "evidence": "Evidence: read"});
    answer(run, id, &a);
}

/// The finished run read: its report and record; a resume of it refused as done.
fn finished(s: &Scratch, w: &Fake, done: &Value) -> (String, String) {
    assert_eq!(done["done"], true, "{done}");
    assert_eq!(done["verdict"], "Warning", "{done}");
    assert!(done.get("resume").is_none(), "{done}");
    let again = submit(&s.run, None, &RESUME, w);
    assert!(matches!(again, Err(AuditError::Done(_))), "{again:?}");
    let report = std::fs::read_to_string(report_path(&s.run)).unwrap();
    assert!(!report.contains("Resume the run"), "{report}");
    assert!(!report.contains("a resume hands them"), "{report}");
    let record = std::fs::read_to_string(record_path(&s.run)).unwrap();
    (report, record)
}

#[test]
fn a_pending_verifier_whose_profile_is_gone_leaves_its_findings_unverifiable_not_resumable() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let (_old, old_root) = installation();
    let tasks = ids(&opened(&s, &old_root, &w));
    let lens = tasks.iter().find(|i| i.starts_with("lens-")).unwrap();
    answer(&s.run, lens, &found(&[finding("High", "tool.py")]));
    for id in tasks.iter().filter(|i| *i != lens) {
        if id.starts_with("dimension-") {
            dimension(&s.run, id);
        } else {
            answer(&s.run, id, &found(&[]));
        }
    }
    let verify = next(&s.run, &w, &Said::default());
    assert_eq!(verify["phase"], "verify", "{verify}");
    let verifier = ids(&verify);
    assert_eq!(verifier.len(), 1, "{verify}");
    retire(&s);
    let (_, done) = moved(&s, &w);
    failed(&s, &done, &verifier);
    assert_eq!(done["unverifiable"], 1, "{done}");
    let (report, record) = finished(&s, &w, &done);
    let line = "- Unverifiable: 1 finding(s) at Medium or above no verifier can judge, as this \
                craft no longer ships their profile (each names it); not judged, and no resume \
                will judge them. An Approve is held at Warning.\n";
    assert!(report.contains(line), "{report}");
    let why = format!(
        "- Why: w (NOT VERIFIED: {WHY}, so no verifier can judge it, and no resume will)\n"
    );
    assert!(report.contains(&why), "{report}");
    assert!(!report.contains("Unjudged:"), "{report}");
    assert!(
        record.contains("\"audit:unverifiable-findings:1\""),
        "{record}"
    );
    assert!(!record.contains("unjudged-findings"), "{record}");
}

#[test]
fn pending_lenses_whose_whole_profile_is_gone_are_named_not_run_and_their_files_unread() {
    let s = scratch(&["tool.py"]);
    let w = Fake::default();
    let (_old, old_root) = installation();
    opened(&s, &old_root, &w);
    let lenses = retire(&s);
    assert!(!lenses.is_empty());
    let (_, step) = moved(&s, &w);
    failed(&s, &step, &lenses);
    let out = handed(&step);
    assert!(
        out.iter().all(|(id, _)| id.starts_with("dimension-")),
        "{step}"
    );
    for (id, _) in &out {
        dimension(&s.run, id);
    }
    let done = next(&s.run, &w, &Said::default());
    let (report, record) = finished(&s, &w, &done);
    let line = format!("- Lenses of retired NOT RUN ({WHY}, so no resume runs them): ");
    assert!(report.contains(&line), "{report}");
    let unlisted = format!(
        "- Lenses of retired cannot be listed by this craft ({WHY}), so no resume runs any it \
         planned: ran none; 1 file(s) of it."
    );
    assert!(report.contains(&unlisted), "{report}");
    assert!(report.contains("- Files: 0 of 1 read"), "{report}");
    assert!(record.contains("\"audit:lens-gone:retired:"), "{record}");
    // Counted unread as the report counts it, though no resume reads it, so the step names none.
    assert!(record.contains("\"audit:unread-files:1\""), "{record}");
    assert!(done.get("unread").is_none(), "{done}");
    assert!(!crate::step::unread_path(&s.run).exists());
}
