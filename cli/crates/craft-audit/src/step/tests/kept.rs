//! The degraded notes of a round its host ended without a submit — a stopping signal cut it short,
//! no account was logged in, or its submit failed — kept in the run's directory beside the answers
//! that landed: the next submit takes them before its own, and forgets them only once the state
//! holding them is saved (realm @nick/craft, node #752).

use craft_step::noted;

use super::{Fake, args, clean, ids, next, open, scratch};
use crate::AuditError;
use crate::state;
use crate::step::{Said, StartOptions, start};

const FILES: [&str; 1] = ["tool.py"];
const KEPT: &str = "round 1: 1 task(s) named `x`, whose prompt body the Codex driver did not find, and ran on the bare task prompt — this run is weaker than a normal one, not broken.";
const SAID: &str = "round 2: a task ran on the host's own model";
/// A round's observations, as the Claude Code driver sets them aside.
const OBSERVED: &str = r#"{"round": 1, "tasks": [{"id": "a", "on": "default", "agent": "craft:rust-reviewer", "got": "answered"}]}"#;

#[test]
fn a_resume_takes_the_kept_notes_before_its_own_into_the_state_and_its_step_and_forgets_them() {
    let s = scratch(&FILES);
    let w = Fake::default();
    let first = open(&s, args(None), &w);
    clean(&s.run, &first);
    noted::keep(&s.run, &[KEPT.to_owned()]).unwrap();
    let said = [SAID.to_owned()];
    let resume = Said {
        resume: true,
        degraded: &said,
        ..Said::default()
    };
    let done = next(&s.run, &w, &resume);
    assert_eq!(done["done"], true, "{done}");
    assert_eq!(done["degraded"], serde_json::json!([KEPT, SAID]), "{done}");
    assert_eq!(state::load(&s.run).unwrap().degraded, [KEPT, SAID]);
    assert!(
        !noted::file(&s.run).exists(),
        "forgotten once the state holds them"
    );
}

#[test]
fn a_stopped_audit_going_on_takes_the_kept_notes_too() {
    let s = scratch(&FILES);
    let w = Fake::default();
    let first = open(&s, args(None), &w);
    let limit = Said {
        limit: Some("usage limit reached"),
        ..Said::default()
    };
    assert!(next(&s.run, &w, &limit)["stopped"].is_object());
    noted::keep(&s.run, &[KEPT.to_owned()]).unwrap();
    let again = next(&s.run, &w, &Said::default());
    assert_eq!(ids(&again), ids(&first), "{again}");
    assert_eq!(state::load(&s.run).unwrap().degraded, [KEPT]);
    assert!(!noted::file(&s.run).exists());
}

#[test]
fn a_submit_whose_state_could_not_be_saved_keeps_the_notes_for_the_next() {
    let s = scratch(&FILES);
    let w = Fake::default();
    let first = open(&s, args(None), &w);
    noted::keep(&s.run, &[KEPT.to_owned()]).unwrap();
    // The state's temporary file a directory: the save fails after the notes were read.
    let blocker = s.run.join("state.json.tmp");
    std::fs::create_dir(&blocker).unwrap();
    let failed = super::super::submit(&s.run, None, &Said::default(), &w);
    std::fs::remove_dir(&blocker).unwrap();
    assert!(failed.is_err(), "{failed:?}");
    assert_eq!(
        noted::kept(&s.run).unwrap(),
        [KEPT],
        "kept until a saved state holds them"
    );
    clean(&s.run, &first);
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    next(&s.run, &w, &resume);
    assert_eq!(state::load(&s.run).unwrap().degraded, [KEPT]);
    assert!(!noted::file(&s.run).exists());
}

#[test]
fn a_fresh_start_over_notes_a_host_kept_is_refused_and_leaves_them() {
    // Kept by a host that held the run, or set aside by one that did not: notes, or only the
    // observations that give them.
    for aside in [0, 1, 2] {
        let s = scratch(&FILES);
        std::fs::create_dir_all(&s.run).unwrap();
        match aside {
            0 => noted::keep(&s.run, &[KEPT.to_owned()]).unwrap(),
            1 => drop(noted::set_aside(&s.run, &[KEPT.to_owned()]).unwrap()),
            _ => drop(craft_step::claude::set_aside(&s.run, Some(OBSERVED), &[]).unwrap()),
        }
        let opts = StartOptions {
            dimensions: None,
            cwd: s.repo.clone(),
            run_dir: s.run.clone(),
            args: args(None),
            gate: None,
        };
        let refused = start(&opts, &Fake::default());
        assert!(
            matches!(&refused, Err(AuditError::RunExists(d)) if *d == s.run),
            "{aside}: {refused:?}"
        );
        assert!(!state::state_path(&s.run).exists());
        assert!(noted::left(&s.run).is_some(), "{aside}: left as it was");
    }
}
