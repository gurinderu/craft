use super::{current, names_of, new_since, roster, taken};
use crate::composition::allow::check;
use crate::profile::Profile;

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_owned()).collect()
}

fn ids(profiles: &[&Profile]) -> Vec<String> {
    profiles.iter().map(|p| p.id.clone()).collect()
}

#[test]
fn a_profile_names_its_roster_then_its_floors_then_its_contract_lens_when_it_has_units() {
    let all = Profile::all().unwrap();
    let rust = all.iter().find(|p| p.id == "rust").unwrap();
    let names = names_of(rust);
    let lenses = rust.lenses.len();
    let floors = rust.floor_lenses.len();
    assert!(floors > 0, "the rust profile has a floor lens");
    assert_eq!(names.len(), lenses + floors + 1, "{names:?}");
    assert_eq!(names[0], format!("rust:{}", rust.lenses[0].id));
    assert_eq!(
        names[lenses],
        format!("rust:{}", rust.floor_lenses[0].id),
        "the floors after the roster"
    );
    assert_eq!(names.last().map(String::as_str), Some("rust:contract"));
    let general = all.iter().find(|p| p.id == "general").unwrap();
    assert!(general.units.is_none());
    assert!(!names_of(general).iter().any(|n| n.ends_with(":contract")));
}

#[test]
fn the_roster_is_every_profiles_names_in_order_and_a_list_of_it_is_accepted_whole() {
    let all = Profile::all().unwrap();
    let r = roster(&all);
    let each: Vec<String> = all.iter().flat_map(names_of).collect();
    assert_eq!(r, each);
    check(&r, &all).unwrap();
}

#[test]
fn a_profile_is_taken_when_some_change_may_give_it_a_file_steps_or_not() {
    let all = Profile::all().unwrap();
    let rust_only = owned(&["src/lib.rs", "Cargo.toml"]);
    assert_eq!(ids(&taken(&rust_only, &all)), ["rust"]);
    // A Markdown file is a runbook's when its change touches a step, the general part's or no
    // part's when not: both may come.
    let with_docs = owned(&["src/lib.rs", "OPS.md", "tool.py"]);
    assert_eq!(
        ids(&taken(&with_docs, &all)),
        ["rust", "runbook", "general"]
    );
    let mixed = owned(&["flake.nix", "src/lib.rs"]);
    assert_eq!(ids(&taken(&mixed, &all)), ["rust", "nix"]);
    assert!(taken(&[], &all).is_empty());
}

#[test]
fn the_composition_is_the_taken_profiles_names_then_the_reviewers() {
    let all = Profile::all().unwrap();
    let rust = all.iter().find(|p| p.id == "rust").unwrap();
    let nix = all.iter().find(|p| p.id == "nix").unwrap();
    let files = owned(&["flake.nix", "src/lib.rs"]);
    let mut want = names_of(rust);
    want.extend(names_of(nix));
    assert_eq!(current(&files, &all, &[]), want);
    want.push("extra:auditor".into());
    assert_eq!(current(&files, &all, &owned(&["auditor"])), want);
    check(&want, &all).unwrap();
}

#[test]
fn new_since_is_what_neither_the_written_roster_nor_the_list_holds() {
    let names = owned(&["rust:tests", "rust:errors", "rust:fresh", "rust:newer"]);
    let roster = owned(&["rust:tests", "rust:errors"]);
    assert_eq!(
        new_since(&names, &roster, &owned(&["rust:newer"])),
        ["rust:fresh"]
    );
    assert!(new_since(&names, &names, &[]).is_empty());
}
