//! The allowed list's names as craft's profiles check them (realm @nick/craft, node #844).

use super::check;
use crate::composition::Refused;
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

/// A lens Rust refines keeps its name: the list allows it as `rust:<id>`, the refined lens itself
/// (realm @nick/craft, nodes #844, #845).
#[test]
fn a_refined_lens_is_named_by_its_profile_and_its_own_id() {
    let p = profiles();
    let errors = p[0].lens("errors").unwrap();
    assert!(!errors.refinements.is_empty());
    let ok = names(&["rust:errors", "rust:intent", "general:errors"]);
    assert_eq!(check(&ok, &p), Ok(()));
}
