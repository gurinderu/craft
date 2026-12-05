//! A shared file of data or project configuration rides on no unit batch when another profile's
//! part holds it, whose lenses read it; one no profile takes rides as before (realm @nick/craft,
//! node #891).

use std::collections::BTreeMap;

use super::*;
use crate::coverage;
use crate::profile::Profile;

fn owned(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| (*s).to_owned()).collect()
}

/// Data the general profile's part holds: off the unit batches.
const TAKEN: [&str; 2] = [
    "content/profiles/rust.json",
    "content/schemas/findings.schema.json",
];
/// Data and project configuration no profile takes: still riding, or no lens would read them.
const NONE: [&str; 4] = [
    "Cargo.lock",
    "package.json",
    ".github/workflows/ci.yml",
    "rust-toolchain.toml",
];
/// A manifest, and configuration another profile holds that carries behaviour: riding as before.
const RIDE: [&str; 2] = ["Cargo.toml", "config/app.yaml"];

fn change() -> Vec<String> {
    let mut all = [files("crates/a", 8), files("crates/b", 8)].concat();
    for group in [&TAKEN[..], &NONE, &RIDE] {
        all.extend(owned(group));
    }
    all
}

#[test]
fn a_shared_file_leaves_the_unit_batches_only_for_another_profile_s_lenses() {
    let profiles = [Profile::rust().unwrap(), Profile::load("general").unwrap()];
    let parts = coverage::assign(&change(), &profiles, &|_| false);
    let part = |i: usize| {
        parts
            .iter()
            .find(|(at, _)| *at == i)
            .map_or_else(Vec::new, |(_, fs)| fs.clone())
    };
    let (rust_part, general) = (part(0), part(1));
    let taken = |f: &str| parts.iter().any(|(_, fs)| fs.iter().any(|x| x == f));
    let roots = owned(&["crates/a", "crates/b"]);
    let packages = vec![pkg("crates/a", "a", &[]), pkg("crates/b", "b", &[])];
    let numstat: BTreeMap<String, u64> = [files("crates/a", 8), files("crates/b", 8)]
        .concat()
        .into_iter()
        .map(|f| (f, 100))
        .collect();
    let g = Graph {
        roots: &roots,
        packages: &packages,
        numstat: &numstat,
    };
    let owns = |f: &str| rust_part.iter().any(|x| x == f);
    let elsewhere = |f: &str| general.iter().any(|x| x == f);
    let parts = Parts {
        owns: &owns,
        elsewhere: &elsewhere,
    };
    let slices = batch_by_unit(&change(), &g, BATCH_BUDGET, parts);
    assert_eq!(slices.len(), 2, "{slices:?}");
    let on = |f: &str| {
        slices
            .iter()
            .filter(|s| s.files.iter().any(|x| x == f))
            .count()
    };
    let intent = profiles[1].reads("intent", &general);
    for f in TAKEN {
        assert!(elsewhere(f), "{f} is the general profile's");
        assert_eq!(on(f), 0, "{f} rides on a unit batch");
        assert!(intent.iter().any(|x| x == f), "{f} unread by intent");
    }
    assert!(profiles[1].lens("intent").is_some_and(|l| l.whole_diff));
    for f in NONE {
        assert!(!taken(f), "{f} is taken by a profile");
        assert_eq!(on(f), 2, "{f} no longer rides, and nothing reads it");
    }
    for f in RIDE {
        assert_eq!(on(f), 2, "{f} no longer rides");
    }
}
