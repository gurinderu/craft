//! What a resume of an audit the binary drives is told is kept by the save that commits its step:
//! a resume that takes nothing leaves the run's state — its resume line and the stop a record
//! names by it — as it stood (realm @nick/craft, nodes #946, #947).

use serde_json::{Map, json};

use super::{Fake, RESUME, args, open, scratch};
use crate::state;
use crate::step::submit_told;

#[test]
fn a_resume_that_takes_nothing_leaves_the_state_and_one_that_goes_on_keeps_what_it_was_told() {
    let s = scratch(&["src/a.rs"]);
    let w = Fake::default();
    open(&s, args(None), &w);
    let path = s.run.join("state.json");
    let before = std::fs::read(&path).unwrap();
    let told = craft_step::stop::Told {
        driven: craft_step::stop::Driven {
            backend: "pi".into(),
            ..craft_step::stop::Driven::default()
        },
        craft_root: None,
        note: Some("this resume ran its tasks elsewhere".into()),
    };
    let mut unknown = Map::new();
    unknown.insert("no-such-task".into(), json!({}));
    submit_told(&s.run, Some(&unknown), &RESUME, Some(&told), &w).unwrap_err();
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "a refused resume told nothing"
    );
    submit_told(&s.run, None, &RESUME, Some(&told), &w).unwrap();
    let kept = state::load(&s.run).unwrap();
    assert_eq!(kept.args.driven.as_ref(), Some(&told.driven));
    assert!(
        kept.notes
            .iter()
            .any(|n| n == "this resume ran its tasks elsewhere"),
        "{:?}",
        kept.notes
    );
}
