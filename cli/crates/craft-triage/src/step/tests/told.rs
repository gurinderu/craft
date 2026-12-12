//! What a resume of a run the binary drives is told is kept by the save that commits its step:
//! a resume that takes nothing leaves the run's state — its resume line and the stop a record
//! names by it — as it stood (realm @nick/craft, nodes #946, #947).

use serde_json::{Map, json};

use super::{Unused, case, git_repo, opts_of};
use crate::state;
use crate::step::{Said, start, submit_told};

fn told() -> craft_step::stop::Told {
    craft_step::stop::Told {
        driven: craft_step::stop::Driven {
            backend: "pi".into(),
            ..craft_step::stop::Driven::default()
        },
        craft_root: Some("/elsewhere".into()),
        note: Some("this resume ran its tasks elsewhere".into()),
    }
}

#[test]
fn a_resume_that_takes_nothing_leaves_the_state_and_one_that_goes_on_keeps_what_it_was_told() {
    let c = case("a dead gather source");
    let (repo, dir) = (git_repo(), tempfile::tempdir().unwrap());
    start(&opts_of(&c, repo.path(), dir.path()), &Unused).unwrap();
    let path = dir.path().join("state.json");
    let before = std::fs::read(&path).unwrap();
    let resume = Said {
        resume: true,
        ..Said::default()
    };
    let mut unknown = Map::new();
    unknown.insert("no-such-task".into(), json!({}));
    let told = told();
    submit_told(dir.path(), Some(&unknown), &resume, Some(&told), &Unused).unwrap_err();
    assert_eq!(
        std::fs::read(&path).unwrap(),
        before,
        "a refused resume told nothing"
    );
    submit_told(dir.path(), None, &resume, Some(&told), &Unused).unwrap();
    let s = state::load(dir.path()).unwrap();
    assert_eq!(s.args.driven.as_ref(), Some(&told.driven));
    assert_eq!(s.args.craft_root.as_deref(), Some("/elsewhere"));
    assert!(
        s.notes
            .iter()
            .any(|n| n == "this resume ran its tasks elsewhere"),
        "{:?}",
        s.notes
    );
}
