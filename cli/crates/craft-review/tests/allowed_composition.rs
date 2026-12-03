//! The reviewer's allowed lenses beside its `[lenses]` states (realm @nick/craft, nodes #844,
//! #644): the list cuts first, then the states hold over what it kept — `off` turns a listed lens
//! off, the fallback for a part `off` would empty keeps only listed lenses, `first-round` holds a
//! listed lens to its first round, and a lens the list does not name is cut and said cut, whatever
//! state it has.
#![expect(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use std::path::{Path, PathBuf};

use common::allowed::{notes, start, state};
use common::{fixture, ids, scout, submit};
use craft_review::composition::State;
use craft_review::step::{self, StartOptions};
use serde_json::{Value, json};

/// A run over the Rust fixture sized `size`, started with the list `listed` and the states
/// `lenses`, its scout picking `errors`: the run's directory, its lens step, and the directories
/// kept alive.
fn lens_step(
    size: &str,
    listed: &[&str],
    lenses: &[(&str, State)],
) -> (PathBuf, Value, [tempfile::TempDir; 2]) {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    common::sized(repo.path(), size);
    let (run, _) = start(repo.path(), out.path(), Some(listed), |o| StartOptions {
        lenses: lenses.iter().map(|(l, s)| ((*l).to_owned(), *s)).collect(),
        ..o
    });
    let s = submit(&run, json!({"scout-rust": scout(size, &["errors"])}));
    (run, s, [repo, out])
}

/// Answers each lens of `s` with no findings, past any critic: the report.
fn report(run: &Path, s: &Value) -> String {
    let lenses: serde_json::Map<String, Value> = ids(s)
        .into_iter()
        .map(|id| (id.clone(), common::lens(&id, &[])))
        .collect();
    let done = common::past_critic(run, step::submit(run, Some(&lenses)).unwrap());
    std::fs::read_to_string(done["report"].as_str().unwrap()).unwrap()
}

#[test]
fn off_turns_a_listed_lens_off() {
    let listed = [
        "rust:errors",
        "rust:correctness",
        "rust:intent",
        "rust:tests",
    ];
    let (run, s, _keep) = lens_step("small", &listed, &[("rust:errors", State::Off)]);
    assert_eq!(
        ids(&s),
        [
            "lens-rust-correctness-r1",
            "lens-rust-intent-r1",
            "lens-rust-tests-r1"
        ]
    );
    let plan = &state(&run)["tracks"][0]["plan"];
    assert_eq!(plan["profileOff"], json!(["errors"]), "{plan}");
    assert!(plan["allowed"].get("cut").is_none(), "{plan}");
}

#[test]
fn a_part_off_would_empty_keeps_only_its_listed_lenses() {
    let listed = ["rust:errors", "rust:tests"];
    let off = [("rust:errors", State::Off), ("rust:tests", State::Off)];
    let (run, s, _keep) = lens_step("small", &listed, &off);
    // Cut first, the plan is errors and tests, both off: they run. Held first, correctness and
    // intent would be all
    // that was left, and the list would cut them — a part with no lens.
    assert_eq!(ids(&s), ["lens-rust-errors-r1", "lens-rust-tests-r1"]);
    let st = state(&run);
    assert!(
        notes(&st).contains(
            "would turn off every lens planned for rust's part (errors, tests): they all run"
        ),
        "{}",
        notes(&st)
    );
    assert_eq!(
        st["tracks"][0]["plan"]["allowed"]["cut"],
        json!(["correctness", "intent"])
    );
}

#[test]
fn an_unlisted_lens_turned_off_or_held_is_cut_and_said_cut_never_held_back_in() {
    let listed = ["rust:errors", "rust:tests"];
    for state_of_intent in [State::Off, State::FirstRound] {
        let (run, s, _keep) = lens_step("small", &listed, &[("rust:intent", state_of_intent)]);
        assert_eq!(ids(&s), ["lens-rust-errors-r1", "lens-rust-tests-r1"]);
        let plan = state(&run)["tracks"][0]["plan"].clone();
        assert_eq!(
            plan["allowed"]["cut"],
            json!(["correctness", "intent"]),
            "{plan}"
        );
        assert!(plan.get("profileOff").is_none(), "{plan}");
        let report = report(&run, &s);
        assert!(
            report.contains("Cut by the reviewer's allowed list: correctness, intent.")
                && !report.contains("Turned off by the reviewer's profile"),
            "{report}"
        );
    }
}

/// The second round's lens step of a medium run under `listed` and `lenses`, whose `errors` found
/// something new in the first.
fn second_round(listed: &[&str], lenses: &[(&str, State)]) -> Vec<String> {
    let (run, s, _keep) = lens_step("medium", listed, lenses);
    let first: serde_json::Map<String, Value> = ids(&s)
        .into_iter()
        .map(|id| {
            let found = if id.contains("-errors-") {
                vec![common::finding("Medium", 1)]
            } else {
                Vec::new()
            };
            (id.clone(), common::lens(&id, &found))
        })
        .collect();
    ids(&step::submit(&run, Some(&first)).unwrap())
}

#[test]
fn first_round_holds_a_listed_lens_to_its_first_round() {
    let listed = ["rust:errors", "rust:tests"];
    assert_eq!(second_round(&listed, &[]), ["lens-rust-errors-r2"]);
    let held = second_round(&listed, &[("rust:errors", State::FirstRound)]);
    assert!(!held.iter().any(|id| id.contains("-errors-")), "{held:?}");
}

#[test]
fn the_start_note_names_only_the_listed_lenses_the_profile_turns_off() {
    let listed = ["rust:errors", "rust:tests"];
    for unlisted in [State::Off, State::FirstRound] {
        let states = [("rust:intent", unlisted), ("rust:tests", State::Off)];
        let (run, _s, _keep) = lens_step("small", &listed, &states);
        let said = notes(&state(&run));
        assert!(said.contains("turned off: rust:tests"), "{said}");
        assert!(!said.contains("rust:intent"), "{said}");
    }
}
