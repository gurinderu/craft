//! The allowed list as the profiles check it and the cut it makes of a plan (realm @nick/craft,
//! node #844).

use serde_json::json;

use super::{Allowed, admits, check, cut};
use crate::composition::Refused;
use crate::plan::Plan;
use crate::profile::Profile;

fn names(n: &[&str]) -> Vec<String> {
    n.iter().map(|s| (*s).to_owned()).collect()
}

fn profiles() -> Vec<Profile> {
    ["rust", "general"]
        .into_iter()
        .map(|p| Profile::load(p).unwrap())
        .collect()
}

fn plan(lenses: &[&str], signal_skipped: &[&str]) -> Plan {
    serde_json::from_value(
        json!({"sizeBucket": "small", "lenses": lenses, "maxRounds": 1,
        "verifyVotes": 1, "isLibrary": false, "securitySensitive": true, "intent": "", "spec": "",
        "churn": [], "repoRules": [], "surfaceDropped": [], "lightSkipped": [],
        "signalSkipped": signal_skipped}),
    )
    .unwrap()
}

fn allowed(n: &[&str], widened: bool) -> Allowed {
    Allowed {
        lenses: names(n),
        widened,
    }
}

#[test]
fn a_list_names_lenses_of_the_profiles_floor_ones_too_each_once() {
    let ok = names(&["rust:tests", "rust:negative-space", "general:correctness"]);
    assert_eq!(check(&ok, &profiles()), Ok(()));
    let refused = |n: &[&str]| check(&names(n), &profiles()).unwrap_err();
    assert_eq!(refused(&["tests"]), Refused::NotQualified("tests".into()));
    assert_eq!(refused(&["rust:"]), Refused::NotQualified("rust:".into()));
    assert_eq!(
        refused(&["rust:tests", "rust:nope"]),
        Refused::NoSuchLens("rust:nope".into())
    );
    assert_eq!(
        refused(&["nope:tests"]),
        Refused::NoSuchLens("nope:tests".into())
    );
    assert_eq!(
        refused(&["rust:tests", "rust:tests"]),
        Refused::Twice("rust:tests".into())
    );
}

#[test]
fn the_list_cuts_every_lens_it_does_not_name_the_floors_and_the_runs_own_asks_too() {
    let mut p = plan(
        &[
            "errors",
            "intent",
            "tests",
            "security",
            "safety",
            "money",
            "negative-space",
            "maintainability",
        ],
        &["performance", "correctness"],
    );
    let list = allowed(
        &["rust:tests", "rust:correctness", "general:security"],
        false,
    );
    let mut asked = names(&["maintainability", "tests"]);
    let (notes, emptied) = cut(&mut p, &list, "rust", &mut asked);
    assert_eq!(p.lenses, ["tests"]);
    assert!(
        p.signal_skipped == ["correctness"],
        "{:?}",
        p.signal_skipped
    );
    let a = p.allowed.unwrap();
    assert_eq!(a.listed, ["tests", "correctness"]);
    assert_eq!(
        a.cut,
        [
            "errors",
            "intent",
            "security",
            "safety",
            "money",
            "negative-space",
            "maintainability"
        ]
    );
    assert!(!a.widened && !emptied);
    assert_eq!(asked, ["tests"]);
    assert_eq!(
        notes,
        [
            "the run asks for rust's maintainability itself, which the reviewer's allowed list does not name: cut, not run"
        ]
    );
}

#[test]
fn all_lenses_names_what_the_list_would_cut_and_cuts_nothing() {
    let mut p = plan(&["errors", "tests"], &["performance"]);
    let mut asked = names(&["errors"]);
    let (notes, emptied) = cut(&mut p, &allowed(&["rust:tests"], true), "rust", &mut asked);
    assert_eq!(p.lenses, ["errors", "tests"]);
    assert_eq!(p.signal_skipped, ["performance"]);
    let a = p.allowed.unwrap();
    assert!(a.widened && a.cut == ["errors"], "{a:?}");
    assert!(notes.is_empty() && !emptied && asked == ["errors"]);
}

#[test]
fn a_plan_the_list_leaves_with_no_lens_is_told_and_one_planned_empty_is_not() {
    let mut p = plan(&["errors", "tests"], &[]);
    let (_, emptied) = cut(
        &mut p,
        &allowed(&["general:tests"], false),
        "rust",
        &mut Vec::new(),
    );
    assert!(emptied && p.lenses.is_empty());
    let mut none = plan(&[], &[]);
    let (_, emptied) = cut(&mut none, &allowed(&[], false), "rust", &mut Vec::new());
    assert!(!emptied);
}

#[test]
fn a_lens_is_admitted_with_no_list_by_the_list_or_by_all_lenses() {
    assert!(admits(None, "rust", "money"));
    let list = allowed(&["rust:tests"], false);
    assert!(admits(Some(&list), "rust", "tests"));
    assert!(!admits(Some(&list), "rust", "money"));
    assert!(!admits(Some(&list), "general", "tests"));
    assert!(admits(
        Some(&allowed(&["rust:tests"], true)),
        "rust",
        "money"
    ));
}

#[test]
fn a_list_names_the_contract_lens_of_a_profile_with_units_and_a_reviewer_as_extra() {
    let ok = names(&["rust:contract", "extra:reviewer", "extra:team.security-v2"]);
    assert_eq!(check(&ok, &profiles()), Ok(()));
    let refused = |n: &[&str]| check(&names(n), &profiles()).unwrap_err();
    assert_eq!(
        refused(&["general:contract"]),
        Refused::NoSuchLens("general:contract".into()),
        "general has no units, so no contract lens"
    );
    assert_eq!(
        refused(&["extra:no agent"]),
        Refused::NoSuchLens("extra:no agent".into())
    );
    assert_eq!(refused(&["extra:"]), Refused::NotQualified("extra:".into()));
}

#[test]
fn a_plan_the_list_left_with_no_lens_is_marked_and_one_with_a_lens_or_widened_is_not() {
    let mut p = plan(&["errors"], &[]);
    cut(
        &mut p,
        &allowed(&["rust:tests"], false),
        "rust",
        &mut Vec::new(),
    );
    assert!(p.allowed.unwrap().emptied);
    let mut p = plan(&["errors", "tests"], &[]);
    cut(
        &mut p,
        &allowed(&["rust:tests"], false),
        "rust",
        &mut Vec::new(),
    );
    assert!(!p.allowed.unwrap().emptied);
    let mut p = plan(&["errors"], &[]);
    cut(
        &mut p,
        &allowed(&["rust:tests"], true),
        "rust",
        &mut Vec::new(),
    );
    assert!(!p.allowed.unwrap().emptied);
}
