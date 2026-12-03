//! A recovery whose stop mark cannot be set files the stop all the same and says the mark lost in
//! its filing's `lost`, never passing over it: the state is left as it stood.

use serde_json::{Value, json};

use super::super::super::stepped_run::ended;
use super::args;
use super::marked::steps;
use crate::unfinished::Kind;
use crate::unfinished::tests::{kinds, store_of, triage};

#[test]
fn a_mark_that_cannot_be_set_is_said_lost_and_the_stop_filed_all_the_same() {
    for kind in [Kind::Triage, Kind::Audit] {
        let (dir, repo, store) = (
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
            tempfile::tempdir().unwrap(),
        );
        if kind == Kind::Audit {
            kinds::audit(dir.path(), repo.path(), craft_audit::state::Phase::Lens);
        } else {
            triage(
                dir.path(),
                repo.path(),
                craft_triage::run::Phase::Validate,
                true,
            );
        }
        // Saved compact, not as a kind pretty-prints it: the mark is refused.
        let state = dir.path().join("state.json");
        let saved: Value = serde_json::from_slice(&std::fs::read(&state).unwrap()).unwrap();
        std::fs::write(&state, saved.to_string()).unwrap();
        let got = ended(
            &args(dir.path(), false, None),
            &steps(kind),
            &store_of(store.path()),
        )
        .unwrap();
        assert_eq!(
            (&got["ending"], &got["filed"]["filed"]),
            (&json!("stopped"), &json!(true)),
            "{kind:?}: {got}"
        );
        let lost = got["filed"]["lost"].as_array().cloned().unwrap_or_default();
        assert!(
            lost.iter().filter_map(Value::as_str).any(|l| l
                .starts_with("the run's stop mark — marking the stop in ")
                && l.contains("cannot be marked")),
            "{kind:?}: {got}"
        );
        assert!(!craft_step::recovered::marked(dir.path()), "{kind:?}");
    }
}
