use super::*;

fn files(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

fn none(_: &str) -> bool {
    false
}

#[test]
fn a_shared_file_rides_on_every_slice_and_small_changes_are_not_sliced() {
    let not_toml = |f: &str| !is_shared(f);
    let not_toml = Parts {
        owns: &not_toml,
        elsewhere: &none,
    };
    assert!(slice_diff(&files(&["a/x.rs", "b/y.rs"]), 12, 6, not_toml).is_empty());
    let fs: Vec<String> = (0..12)
        .map(|i| format!("{}/m/f{i}.rs", if i % 2 == 0 { "a" } else { "b" }))
        .chain(["Cargo.toml".to_owned()])
        .collect();
    let slices = slice_diff(&fs, 12, 6, not_toml);
    assert_eq!(slices.len(), 2);
    assert!(
        slices
            .iter()
            .all(|s| s.files.contains(&"Cargo.toml".to_owned()))
    );
    assert_eq!(group_key("a.rs", 2), ".");
    assert_eq!(group_key("a/b/c.rs", 2), "a/b");
}

/// One slice per budget's lines begun, between one and the cap; a part git could not count keeps
/// the cap (realm @nick/craft, node #633).
#[test]
fn the_slice_count_follows_the_changed_lines() {
    let n = |lines| slice_count(lines, 1500, 6);
    assert_eq!(n(None), 6);
    assert_eq!(n(Some(0)), 1);
    assert_eq!(n(Some(409)), 1);
    assert_eq!(n(Some(1500)), 1);
    assert_eq!(n(Some(1501)), 2);
    assert_eq!(n(Some(4500)), 3);
    assert_eq!(n(Some(9001)), 6);
    assert_eq!(n(Some(u64::MAX)), 6);
    assert_eq!(
        slice_count(Some(10), 0, 6),
        6,
        "a zero budget counts each line"
    );
    assert_eq!(slice_count(Some(10), 1500, 0), 1);
}

/// Shared files no profile takes, ten of them: more than ride on a slice.
const UNTAKEN: [&str; 10] = [
    "Cargo.lock",
    "clippy.toml",
    "codecov.yml",
    "deny.toml",
    "renovate.json",
    "rust-toolchain.toml",
    "rustfmt.toml",
    ".github/dependabot.yml",
    ".github/workflows/ci.yml",
    ".github/workflows/x.yml",
];

fn rust_part(f: &str) -> bool {
    f.ends_with(".rs") || f.ends_with("Cargo.toml")
}

/// A shared file no profile takes, past the riders' cap, is partitioned rather than dropped: the
/// cap bounds a slice's context, never what the run reads (realm @nick/craft, node #891).
#[test]
fn a_shared_file_no_profile_takes_past_the_cap_is_in_a_slice_not_dropped() {
    let fs: Vec<String> = (0..12)
        .map(|i| format!("{}/m/f{i}.rs", if i % 2 == 0 { "a" } else { "b" }))
        .chain(files(&UNTAKEN))
        .collect();
    let parts = Parts {
        owns: &rust_part,
        elsewhere: &none,
    };
    let slices = slice_diff(&fs, 12, 6, parts);
    for f in UNTAKEN {
        assert!(
            slices.iter().any(|s| s.files.iter().any(|x| x == f)),
            "{f} in no slice: {slices:?}"
        );
    }
    // One another profile's part holds is that profile's to read.
    let general = |f: &str| UNTAKEN.contains(&f);
    let parts = Parts {
        owns: &rust_part,
        elsewhere: &general,
    };
    let (shared, owned) = partition_owned(&fs, parts);
    assert_eq!(shared.len(), MAX_SHARED_PER_SLICE);
    assert!(!owned.iter().any(|f| general(f)), "{owned:?}");
}

/// The profile's own manifests take the riders' places first: a crate's manifest is not pushed out
/// by lockfiles, toolchain or CI files sorting before it.
#[test]
fn a_manifest_is_never_pushed_out_of_the_riders_by_other_shared_files() {
    let fs: Vec<String> = files(&UNTAKEN)
        .into_iter()
        .chain(files(&["crates/a/Cargo.toml", "crates/a/src/x.rs"]))
        .collect();
    let parts = Parts {
        owns: &rust_part,
        elsewhere: &none,
    };
    let (shared, owned) = partition_owned(&fs, parts);
    assert!(
        shared.contains(&"crates/a/Cargo.toml".to_owned()),
        "{shared:?}"
    );
    assert!(
        !owned.contains(&"crates/a/Cargo.toml".to_owned()),
        "{owned:?}"
    );
}
