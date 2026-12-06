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
            None,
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

#[test]
fn a_review_whose_mark_cannot_be_set_is_said_lost_and_its_stop_filed_all_the_same() {
    use super::super::review::Fake;
    use crate::recover::reviewed;
    let (dir, repo, store) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let w = store_of(store.path());
    crate::run::marked_tests::review(dir.path(), repo.path());
    let ctx = craft_review::filing::Ctx {
        repo: repo.path().display().to_string(),
        root: Some(String::new()),
        craft_version: "0.62.0".into(),
        ..craft_review::filing::Ctx::default()
    };
    let step = json!({"run": dir.path(), "done": false, "tasks": [], "phase": "verify"});
    craft_review::filing::open(dir.path(), ctx, "", &step, &w);
    let state = dir.path().join("state.json");
    let saved: Value = serde_json::from_slice(&std::fs::read(&state).unwrap()).unwrap();
    std::fs::write(&state, saved.to_string()).unwrap();
    let f = Fake {
        status: Some(json!({"run": dir.path(), "done": false, "phase": "verify", "round": 1})),
        ..Fake::default()
    };
    let mut a = super::super::review::args(false, None, false);
    a.lost.run = dir.path().to_path_buf();
    let got = reviewed::ended(&a, &f, &w, None).unwrap();
    assert_eq!(
        (&got["ending"], &got["filed"]["filed"]),
        (&json!("stopped"), &json!(true)),
        "{got}"
    );
    let lost = got["filed"]["lost"].as_array().cloned().unwrap_or_default();
    assert!(
        lost.iter().filter_map(Value::as_str).any(|l| l
            .starts_with("the run's stop mark — marking the stop in ")
            && l.contains("cannot be marked")),
        "{got}"
    );
    assert!(!craft_step::recovered::marked(dir.path()));
}
