//! Data and project configuration ride on no unit batch: the profile that takes such a file reads
//! it with its own lenses, its whole-diff ones among them (realm @nick/craft, node #891).

use std::collections::BTreeMap;

use super::*;
use crate::coverage;
use crate::profile::Profile;

fn owned(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// The shared files of a workspace's change: data and project configuration, which ride on no
/// unit batch, and the manifests and configuration, which still do.
const OFF: [&str; 5] = [
    "Cargo.lock",
    "package.json",
    "content/profiles/rust.json",
    "content/schemas/findings.schema.json",
    ".github/workflows/ci.yml",
];
const RIDE: [&str; 2] = ["Cargo.toml", "config/app.yaml"];

fn change() -> Vec<String> {
    let mut all = [files("crates/a", 8), files("crates/b", 8)].concat();
    all.extend(owned(&OFF));
    all.extend(owned(&RIDE));
    all
}

fn batches(owns: &dyn Fn(&str) -> bool) -> Vec<Slice> {
    let roots = owned(&["crates/a", "crates/b"]);
    let packages = vec![pkg("crates/a", "a", &[]), pkg("crates/b", "b", &[])];
    let numstat: BTreeMap<String, u64> = change()
        .into_iter()
        .filter(|f| f.ends_with(".rs"))
        .map(|f| (f, 100))
        .collect();
    let g = Graph {
        roots: &roots,
        packages: &packages,
        numstat: &numstat,
    };
    batch_by_unit(&change(), &g, BATCH_BUDGET, owns)
}

#[test]
fn data_and_project_configuration_ride_on_no_unit_batch_and_a_whole_diff_lens_reads_them() {
    let slices = batches(&rust);
    assert_eq!(slices.len(), 2, "{slices:?}");
    for s in &slices {
        for f in OFF {
            assert!(!s.files.iter().any(|x| x == f), "{f} rides on {}", s.key);
        }
        for f in RIDE {
            assert!(s.files.iter().any(|x| x == f), "{f} misses {}", s.key);
        }
    }
    // Coverage is the parts' assignment, not the slices: each file off the batches is taken by the
    // general profile, whose whole-diff intent lens reads it, or by none, as before.
    let profiles = [Profile::rust().unwrap(), Profile::load("general").unwrap()];
    let parts = coverage::assign(&change(), &profiles, &|_| false);
    let general = &parts.iter().find(|(i, _)| *i == 1).unwrap().1;
    let read = profiles[1].reads("intent", general);
    for f in OFF {
        let taken = parts.iter().any(|(_, fs)| fs.iter().any(|x| x == f));
        let by_general = general.iter().any(|x| x == f);
        assert!(!taken || by_general, "{f} taken by the Rust part");
        assert!(!by_general || read.iter().any(|x| x == f), "{f} unread");
    }
    assert!(
        profiles[1].lens("intent").is_some_and(|l| l.whole_diff),
        "the general intent lens judges the change whole"
    );
}

/// A data file the unit profile owns is not lost when it rides on no batch: it is partitioned like
/// any owned file, in exactly one slice.
#[test]
fn an_owned_data_file_off_the_riders_is_in_exactly_one_slice() {
    let owns = |f: &str| rust(f) || f == "Cargo.lock";
    let slices = batches(&owns);
    let holding = slices
        .iter()
        .filter(|s| s.files.iter().any(|x| x == "Cargo.lock"))
        .count();
    assert_eq!(holding, 1, "{slices:?}");
}
