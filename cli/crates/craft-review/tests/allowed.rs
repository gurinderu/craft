//! The reviewer's allowed lenses end to end over a fixture repository (realm @nick/craft, node
//! #844): the list is the whole composition — the scout chooses among it, no floor, signal or run
//! request adds a lens outside it, a part it leaves with no lens is a coverage gap that holds the
//! verdict (`allowed_gap.rs`), and with no list the plan is as before.
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

mod common;

use common::allowed::{notes, start, state};
use common::{fixture, git, ids, scout, submit};
use craft_review::step::StartOptions;
use serde_json::{Value, json};

/// The fixture with a change whose identifiers name money: the money lens's diff signal.
fn money_fixture() -> tempfile::TempDir {
    let repo = fixture(true);
    std::fs::write(
        repo.path().join("src/lib.rs"),
        "pub fn price(amount: u64) -> u64 { amount }\n",
    )
    .unwrap();
    git(repo.path(), &["add", "."]);
    git(repo.path(), &["commit", "-q", "--amend", "--no-edit"]);
    repo
}

/// The scout's answer picking `lenses`, security-sensitive.
fn sensitive(lenses: &[&str]) -> Value {
    let mut s = scout("small", lenses);
    s.as_object_mut()
        .unwrap()
        .insert("securitySensitive".into(), json!(true));
    s
}

const LISTED: &[&str] = &["rust:tests", "rust:correctness"];

#[test]
fn only_the_listed_lenses_run_though_money_signals_and_every_floor_and_ask_would_add_more() {
    let (repo, out) = (money_fixture(), tempfile::tempdir().unwrap());
    let (run, _) = start(repo.path(), out.path(), Some(LISTED), |o| StartOptions {
        strict: true,
        optional: Some("api-idioms".into()),
        ..o
    });
    let s = submit(
        &run,
        json!({"scout-rust": sensitive(&["money", "correctness", "errors", "security"])}),
    );
    assert_eq!(ids(&s), ["lens-rust-correctness-r1", "lens-rust-tests-r1"]);
    let st = state(&run);
    let cut = &st["tracks"][0]["plan"]["allowed"];
    for lens in [
        "money",
        "errors",
        "security",
        "safety",
        "intent",
        "maintainability",
        "api-idioms",
        "negative-space",
    ] {
        assert!(
            cut["cut"].as_array().unwrap().contains(&json!(lens)),
            "{lens}: {cut}"
        );
    }
    assert_eq!(cut["listed"], json!(["tests", "correctness"]));
    let said = notes(&st);
    assert!(
        said.contains("the reviewer's allowed list is the whole composition: rust:tests, rust:correctness")
            && said.contains("the run asks for rust's api-idioms, maintainability itself, which the reviewer's allowed list does not name"),
        "{said}"
    );
}

#[test]
fn the_money_signal_fires_on_this_change_without_a_list() {
    let (repo, out) = (money_fixture(), tempfile::tempdir().unwrap());
    let (run, _) = start(repo.path(), out.path(), None, |o| o);
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert!(
        ids(&s).contains(&"lens-rust-money-r1".to_owned()),
        "{:?}",
        ids(&s)
    );
}

#[test]
fn the_scout_may_narrow_the_list_and_is_shown_only_its_lenses() {
    let (repo, out) = (money_fixture(), tempfile::tempdir().unwrap());
    // Not `LISTED`: its correctness is always planned, so the scout would have no say.
    let listed: &[&str] = &["rust:tests", "rust:security"];
    let (run, s) = start(repo.path(), out.path(), Some(listed), |o| o);
    let prompt = common::prompt_of(&s["tasks"][0]);
    let rust = craft_review::profile::Profile::load("rust").unwrap();
    let shown: Vec<String> = rust
        .roster()
        .into_iter()
        .filter(|l| l == "tests" || l == "security")
        .collect();
    assert!(
        prompt.contains(&serde_json::to_string(&shown).unwrap()),
        "{prompt}"
    );
    assert!(!prompt.contains(&serde_json::to_string(&rust.roster()).unwrap()));
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(ids(&s), ["lens-rust-tests-r1"], "of the two, one is needed");
}

#[test]
fn the_scout_is_told_only_the_listed_lenses_among_those_the_engine_adds_itself() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let listed: &[&str] = &["rust:tests", "rust:performance"];
    let (_, s) = start(repo.path(), out.path(), Some(listed), |o| o);
    let prompt = common::prompt_of(&s["tasks"][0]);
    let rust = craft_review::profile::Profile::load("rust").unwrap();
    let conditional = rust.lenses.iter().filter(|l| l.conditional).count();
    assert!(conditional > 1, "the profile has more than the one listed");
    assert!(prompt.contains(r#"EXCEPT ["performance"] —"#), "{prompt}");
}

#[test]
fn without_a_list_the_plan_and_the_context_are_as_before() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (_, s) = common::small_run(repo.path(), out.path());
    let st = state(&out.path().join("run"));
    assert!(st["tracks"][0]["plan"].get("allowed").is_none(), "{st}");
    assert!(st["context"].get("allowed").is_none(), "{st}");
    assert!(!notes(&st).contains("allowed list"));
    assert_eq!(ids(&s).len(), 4);
}

#[test]
fn a_name_that_is_no_lens_allows_nothing_and_is_said() {
    let (repo, out) = (fixture(true), tempfile::tempdir().unwrap());
    let (run, _) = start(
        repo.path(),
        out.path(),
        Some(&["rust:tests", "rust:nope"]),
        |o| o,
    );
    let s = submit(&run, json!({"scout-rust": scout("small", &["errors"])}));
    assert_eq!(ids(&s), ["lens-rust-tests-r1"]);
    assert!(
        notes(&state(&run)).contains("names rust:nope, no lens of craft's profiles"),
        "{}",
        notes(&state(&run))
    );
}
