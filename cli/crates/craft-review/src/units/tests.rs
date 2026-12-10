use std::path::Path;

use super::*;
use crate::profile::Profile;
use crate::state::Track;

#[test]
fn a_profile_without_units_or_a_failed_discovery_keeps_the_normal_mode_with_its_reason() {
    let profiles = [
        Profile::load("nix").unwrap(),
        Profile::load("rust").unwrap(),
    ];
    let tracks = [
        Track::new("nix", Vec::new()),
        Track::new("rust", Vec::new()),
    ];
    let none = Path::new("/nonexistent/craft-units");
    let units = open(
        true,
        none,
        crate::git::Since::MergeBase("origin/main"),
        &[],
        &tracks,
        &profiles,
    );
    assert!(units.tracks.is_empty());
    assert_eq!(
        units.notices[0],
        "Unit mode not available for Nix: its profile finds no units — the review ran in the normal mode."
    );
    assert!(
        units.notices[1]
            .starts_with("Unit mode skipped, the crate probe failed on the Rust change ("),
        "{}",
        units.notices[1]
    );
    assert_eq!(
        open(
            false,
            none,
            crate::git::Since::MergeBase("origin/main"),
            &[],
            &tracks,
            &profiles
        ),
        Units::default()
    );
}

#[test]
fn the_general_profile_s_slices_carry_no_project_configuration_and_the_rust_ones_keep_their_manifests()
 {
    let py: Vec<String> = (0..12)
        .map(|i| format!("{}/m/f{i}.py", if i % 2 == 0 { "a" } else { "b" }))
        .collect();
    let rs: Vec<String> = (0..12)
        .map(|i| format!("{}/m/f{i}.rs", if i % 2 == 0 { "c" } else { "d" }))
        .collect();
    let shared = ["package.json".to_owned(), "Cargo.toml".to_owned()];
    let files = [py.clone(), rs.clone(), shared.to_vec()].concat();
    let profiles = [
        Profile::load("rust").unwrap(),
        Profile::load("general").unwrap(),
    ];
    let tracks = [
        Track::new("rust", [rs, vec!["Cargo.toml".into()]].concat()),
        Track::new("general", py),
    ];
    let units = open(
        false,
        Path::new("/nonexistent"),
        crate::git::Since::MergeBase("origin/main"),
        &files,
        &tracks,
        &profiles,
    );
    let general = &units.directory["general"];
    assert_eq!(general.len(), 2);
    assert!(
        general
            .iter()
            .flat_map(|s| &s.files)
            .all(|f| f.ends_with(".py")),
        "{general:?}"
    );
    let rust = &units.directory["rust"];
    assert!(
        rust.iter()
            .all(|s| s.files.contains(&"Cargo.toml".to_owned())),
        "{rust:?}"
    );
    assert!(
        rust.iter()
            .flat_map(|s| &s.files)
            .all(|f| !f.ends_with(".py")),
        "{rust:?}"
    );
}

/// The general profile slices over no data file (realm @nick/craft, node #625): its schemas,
/// fixtures and golden files neither ride on a slice nor make one of their own, and a part of
/// nothing but data is not sliced at all.
#[test]
fn the_general_profile_slices_over_source_only() {
    let py: Vec<String> = (0..12)
        .map(|i| format!("{}/m/f{i}.py", if i % 2 == 0 { "a" } else { "b" }))
        .collect();
    let data: Vec<String> = (0..20)
        .map(|i| format!("content/{}/c{i}.json", if i % 2 == 0 { "p" } else { "s" }))
        .chain(["tests/fixtures/x.py".to_owned(), "data/rows.csv".to_owned()])
        .collect();
    let profiles = [Profile::load("general").unwrap()];
    let slices = |files: Vec<String>| {
        let tracks = [Track::new("general", files.clone())];
        let none = Path::new("/nonexistent");
        open(
            false,
            none,
            crate::git::Since::MergeBase("origin/main"),
            &files,
            &tracks,
            &profiles,
        )
        .directory
    };
    let units = slices([py, data.clone()].concat());
    let general = &units["general"];
    assert_eq!(general.len(), 2, "{general:?}");
    assert!(
        general
            .iter()
            .flat_map(|s| &s.files)
            .all(|f| f.ends_with(".py") && !f.contains("fixtures")),
        "{general:?}"
    );
    assert!(slices(data).is_empty(), "nothing but data is not sliced");
}

/// A thin edit over many directories — 60 files in 20 of them, 409 lines — was cut into the six
/// directory slices a large change gets, one dispatch per sliceable lens each; cut by its lines it
/// is one slice, so each lens runs once over the whole part, every file in it (realm @nick/craft,
/// node #633). A change of many lines keeps its slices, every file in exactly one of them.
#[test]
fn a_thin_edit_over_many_directories_is_not_sliced_and_a_wide_one_keeps_every_file() {
    let rs: Vec<String> = (0..60)
        .map(|i| format!("crates/c{}/src/f{i}.rs", i % 20))
        .collect();
    let rust = Profile::load("rust").unwrap();
    let track = Track::new("rust", rs.clone());
    let each = |n: u64| -> std::collections::BTreeMap<String, u64> {
        rs.iter().map(|f| (f.clone(), n)).collect()
    };
    let slices = |by: Option<&std::collections::BTreeMap<String, u64>>| {
        open::normal_slices(&rust, &track, &|_| false, &rs, by)
    };
    assert_eq!(slices(None).len(), 6, "uncounted, as before: the cap");
    let thin = each(7);
    assert!(
        slices(Some(&thin)).is_empty(),
        "420 lines: {:?}",
        slices(Some(&thin))
    );
    let wide_lines = each(70);
    let wide = slices(Some(&wide_lines));
    assert_eq!(wide.len(), 3, "4200 lines: {wide:?}");
    let mut covered: Vec<&String> = wide.iter().flat_map(|s| &s.files).collect();
    covered.sort();
    let mut all: Vec<&String> = rs.iter().collect();
    all.sort();
    assert_eq!(covered, all, "every file in exactly one slice");
}

/// The lines that cut a part are those of the files its slices partition: a regenerated lockfile
/// riding on every slice, or a data file the general profile's lenses never read, adds no slice
/// (realm @nick/craft, node #633).
#[test]
fn a_regenerated_lockfile_or_data_file_beside_a_thin_edit_adds_no_slice() {
    let py: Vec<String> = (0..30)
        .map(|i| format!("pkg{}/m/f{i}.py", i % 10))
        .collect();
    let data = [
        "package-lock.json".to_owned(),
        "content/parity/cases.json".to_owned(),
    ];
    let general = Profile::load("general").unwrap();
    let track = Track::new("general", [py.clone(), data.to_vec()].concat());
    let mut by: std::collections::BTreeMap<String, u64> =
        py.iter().map(|f| (f.clone(), 5)).collect();
    by.extend(data.iter().map(|f| (f.clone(), 20_000)));
    let all = [py, data.to_vec()].concat();
    assert!(open::normal_slices(&general, &track, &|_| false, &all, Some(&by)).is_empty());
    let rs: Vec<String> = (0..30)
        .map(|i| format!("crates/c{}/src/f{i}.rs", i % 10))
        .chain(["Cargo.lock".to_owned()])
        .collect();
    let rust = Profile::load("rust").unwrap();
    let track = Track::new("rust", rs.clone());
    let by: std::collections::BTreeMap<String, u64> = rs
        .iter()
        .map(|f| (f.clone(), if f == "Cargo.lock" { 20_000 } else { 5 }))
        .collect();
    assert!(open::normal_slices(&rust, &track, &|_| false, &rs, Some(&by)).is_empty());
}
