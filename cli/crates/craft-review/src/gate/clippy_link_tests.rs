//! A clippy warning named through a symlink, as rustc prints the path it was given: placed on the
//! file it leads to, which is what git names, and never on one its name only reads like.

use std::path::{Path, PathBuf};
use std::time::Duration;

use super::check::{Cx, Over};
use super::clippy::led_to;
use super::clippy_place_tests::{NOWHERE, asked, at, checkout, one, warning};
use super::lines::Lines;
use super::runner::Runner;
use super::tests::git;

const ROOT: &str = "Cargo.toml";
const MEMBER: &str = "crates/a/Cargo.toml";

#[test]
fn a_source_in_a_symlinked_directory_is_placed_on_the_real_file() {
    let changed = ["real/x.rs"];
    let (_dir, top) = checkout(&[ROOT, "src/lib.rs", "link -> real"], &changed);
    let absolute = top.join("src/../link/x.rs").display().to_string();
    for file in ["src/../link/x.rs", "sub/src/../link/x.rs", &absolute] {
        let placed = one(&top, &changed, (ROOT, file));
        assert_eq!(placed, at("real/x.rs"), "{file}");
    }
}

#[test]
fn a_symlinked_source_is_placed_on_the_real_file() {
    let changed = ["real/y.rs"];
    let (_dir, top) = checkout(&[ROOT, "src/gen/y.rs -> ../../real/y.rs"], &changed);
    let placed = one(&top, &changed, (ROOT, "src/gen/y.rs"));
    assert_eq!(placed, at("real/y.rs"));
}

#[test]
fn a_symlink_the_change_adds_takes_no_warning_of_the_file_it_leads_to() {
    // git's one line of a symlink is where it leads, not the first of that file.
    let link = "src/y.rs -> ../real/y.rs";
    let both = ["src/y.rs", "real/y.rs"];
    let (_dir, top) = checkout(&[ROOT], &[link, "real/y.rs"]);
    let placed = one(&top, &both, (ROOT, "src/y.rs"));
    assert_eq!(placed, at("real/y.rs"), "both added");
    let (_dir, top) = checkout(&[ROOT, "real/y.rs"], &[link]);
    let placed = one(&top, &["src/y.rs"], (ROOT, "src/y.rs"));
    assert_eq!(placed, NOWHERE, "the file was there before");
}

#[test]
fn a_symlink_out_of_the_checkout_leads_to_no_changed_file() {
    let links = ["link -> ../out", "src/y.rs -> ../../out/x.rs"];
    let changed = ["x.rs", "out/x.rs", links[1]];
    let (dir, top) = checkout(&[ROOT, links[0]], &changed);
    std::fs::create_dir(dir.path().join("out")).unwrap();
    std::fs::write(dir.path().join("out/x.rs"), "pub fn f() {}\n").unwrap();
    for file in ["link/x.rs", "src/y.rs"] {
        let placed = one(&top, &["x.rs", "out/x.rs", "src/y.rs"], (ROOT, file));
        assert_eq!(placed, NOWHERE, "{file}");
    }
}

#[test]
fn an_unchanged_file_behind_a_symlink_takes_no_seed_for_a_changed_one() {
    let changed = ["x.rs", "src/x.rs"];
    let (_dir, top) = checkout(&[ROOT, "real/x.rs", "link -> real"], &changed);
    let placed = one(&top, &changed, (ROOT, "src/../link/x.rs"));
    assert_eq!(placed, NOWHERE);
}

#[test]
fn a_parent_directory_after_a_symlink_is_the_one_the_file_system_takes() {
    // `link/..` is `deep`, not the checkout's top.
    let (theirs, own) = ("deep/x.rs", "x.rs");
    for (changed, unchanged, placed) in [(theirs, own, at(theirs)), (own, theirs, NOWHERE)] {
        let there = [ROOT, "deep/real/z.rs", "link -> deep/real", unchanged];
        let (_dir, top) = checkout(&there, &[changed]);
        let absolute = top.join("link/../x.rs").display().to_string();
        for file in ["link/../x.rs", &absolute] {
            let got = one(&top, &[changed], (ROOT, file));
            assert_eq!(got, placed, "{changed} changed, {file}");
        }
    }
}

#[test]
fn two_names_of_one_real_file_are_no_ambiguity() {
    let changed = ["crates/a/src/lib.rs"];
    let (_dir, top) = checkout(&[ROOT, MEMBER, "src -> crates/a/src"], &changed);
    // `one` holds cargo to no further call.
    let placed = one(&top, &changed, (MEMBER, "src/lib.rs"));
    assert_eq!(placed, at("crates/a/src/lib.rs"));
}

#[test]
fn the_workspace_root_picks_among_real_files_by_the_one_its_own_name_leads_to() {
    // Three directories hold the name, the member's and `crates` the same file.
    let changed = ["crates/a/src/lib.rs", "src/lib.rs"];
    let (_dir, top) = checkout(&[ROOT, MEMBER, "crates/src -> a/src"], &changed);
    let manifest = top.join(MEMBER).display().to_string();
    let w = [warning(&manifest, "src/lib.rs", "m")];
    for (root, file) in [
        ("crates", changed[0]),
        ("crates/a", changed[0]),
        (".", changed[1]),
    ] {
        let root = top.join(root).join(ROOT);
        let named = format!("echo '{{\"root\":\"{}\"}}'", root.display());
        let (placed, _) = asked(&top, &changed, &w, &named);
        assert_eq!(placed, at(file), "the workspace of {}", root.display());
    }
}

#[test]
fn a_top_that_is_itself_a_symlink_holds_the_real_file() {
    // git names the top resolved; a Windows path resolved is still spelled otherwise than git's.
    let (dir, top) = checkout(&["link -> real"], &["real/x.rs"]);
    let via = dir.path().join("via");
    std::os::unix::fs::symlink(top, &via).unwrap();
    let cx = Cx {
        runner: &Runner::new(Duration::ZERO, None, dir.path().to_owned()),
        top: &via,
        files: &["real/x.rs".to_owned()],
        lines: &Lines::default(),
        profile: "rust",
        scope: None,
        projects: None,
        locked: false,
        over: Over::Change,
    };
    let placed = led_to(&cx, &via.join("link/x.rs"));
    assert_eq!(placed, Some("real/x.rs"));
}

/// Moves `path` of the checkout out of it, git told to go on reading `file`, there, from its index.
fn away(top: &Path, path: &str, file: &str) -> PathBuf {
    git(top, &["update-index", "--skip-worktree", file]);
    let out = top.parent().unwrap().join("away");
    std::fs::rename(top.join(path), &out).unwrap();
    out
}

#[test]
fn a_file_git_names_as_rustc_does_is_placed_wherever_its_directory_is_kept() {
    let changed = ["gen/x.rs"];
    let (_dir, top) = checkout(&[ROOT], &changed);
    let out = away(&top, "gen", "gen/x.rs");
    std::os::unix::fs::symlink(out, top.join("gen")).unwrap();
    assert_eq!(one(&top, &changed, (ROOT, "gen/x.rs")), at("gen/x.rs"));
}

#[test]
fn an_absolute_name_that_cannot_be_resolved_is_taken_as_written() {
    let changed = ["src/x.rs"];
    let (_dir, top) = checkout(&[ROOT], &changed);
    away(&top, "src/x.rs", "src/x.rs");
    let own = top.join("src/../src/x.rs").display().to_string();
    assert_eq!(one(&top, &changed, (ROOT, &own)), at("src/x.rs"));
}
