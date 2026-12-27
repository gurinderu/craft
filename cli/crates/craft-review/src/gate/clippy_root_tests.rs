//! A clippy warning whose name several directories hold, from its package's upward: only the root of
//! the workspace the run lints says which it is, cargo asked for it once per run, where clippy runs.

use std::path::Path;

use super::Status;
use super::clippy_place_tests::{NOWHERE, Placed, asked, at, checkout, warning};
use super::devshell_tests::{DEVELOP, HAS_SHELL, World, gate_of, world};

const ROOT: &str = "Cargo.toml";
const MEMBER: &str = "crates/a/Cargo.toml";

/// The script of a cargo that names the workspace root's manifest `root`.
fn names(root: &Path) -> String {
    format!("printf '%s\\n' '{{\"root\":\"{}\"}}'", root.display())
}

/// One warning at `file` reported in the member, over `changed`, cargo's other calls running
/// `other`.
fn member(top: &Path, changed: &[&str], file: &str, other: &str) -> (Placed, Vec<String>) {
    let manifest = top.join(MEMBER).display().to_string();
    asked(top, changed, &[warning(&manifest, file, "m")], other)
}

#[test]
fn a_root_manifest_warning_reported_under_a_member_is_placed_on_the_root_manifest() {
    let (_dir, top) = checkout(&[MEMBER], &[ROOT]);
    let (placed, _) = member(&top, &[ROOT], "Cargo.toml", &names(&top.join(ROOT)));
    assert_eq!(placed, at(ROOT));
}

#[test]
fn a_root_manifest_warning_is_not_put_on_the_changed_manifest_of_the_member() {
    let (_dir, top) = checkout(&[ROOT], &[MEMBER]);
    let (placed, _) = member(&top, &[MEMBER], "Cargo.toml", &names(&top.join(ROOT)));
    assert_eq!(placed, NOWHERE);
}

#[test]
fn a_source_both_a_root_package_and_a_member_hold_is_the_one_under_the_runs_workspace_root() {
    let changed = ["src/lib.rs", "crates/a/src/lib.rs"];
    let (_dir, top) = checkout(&[ROOT, MEMBER], &changed);
    for (root, file) in [(ROOT, "src/lib.rs"), (MEMBER, "crates/a/src/lib.rs")] {
        let (placed, _) = member(&top, &changed, "src/lib.rs", &names(&top.join(root)));
        assert_eq!(placed, at(file), "the workspace of {root}");
    }
}

#[test]
fn a_workspace_root_above_the_checkout_decides_among_several_files() {
    // The checkout is `sub` of its parent, and holds a `sub` of its own.
    let changed = ["src/lib.rs", "sub/src/lib.rs"];
    let (_dir, top) = checkout(&[ROOT, MEMBER], &changed);
    for (root, file) in [(top.parent().unwrap(), changed[0]), (&*top, changed[1])] {
        let (placed, _) = member(&top, &changed, "sub/src/lib.rs", &names(&root.join(ROOT)));
        assert_eq!(placed, at(file), "the workspace of {}", root.display());
    }
}

#[test]
fn a_backslashed_workspace_root_is_read_as_a_slashed_one() {
    let (_dir, top) = checkout(&[MEMBER], &[ROOT]);
    let root = top.join(ROOT).display().to_string().replace('/', r"\\");
    let (placed, _) = member(&top, &[ROOT], "Cargo.toml", &names(Path::new(&root)));
    assert_eq!(placed, at(ROOT));
}

#[test]
fn without_a_workspace_root_among_them_the_warning_is_noted_and_placed_nowhere() {
    let changed = [ROOT, MEMBER];
    let (_dir, top) = checkout(&["src/lib.rs"], &changed);
    let elsewhere = names(&top.join("crates/Cargo.toml"));
    let failed = format!("{}; exit 1", names(&top.join(ROOT)));
    for other in ["exit 1", "echo '{}'", "echo no json", &failed, &elsewhere] {
        // `asked` holds the track to a pass, whatever became of the call.
        let ((seeded, notes), _) = member(&top, &changed, "Cargo.toml", other);
        assert!(seeded.is_empty(), "{other}: {seeded:?}");
        let [note] = notes.as_slice() else {
            panic!("{other}: one note, not {notes:?}");
        };
        assert!(note.starts_with("clippy: 1 warning(s) "), "{note}");
        assert!(note.contains("or several do"), "{note}");
        assert!(note.ends_with(": Cargo.toml"), "{note}");
    }
}

#[test]
fn cargo_is_asked_once_per_run_by_the_runs_own_manifest() {
    let changed = ["src/lib.rs", "crates/a/src/lib.rs"];
    let (_dir, top) = checkout(&[ROOT, MEMBER], &changed);
    let manifest = top.join(MEMBER).display().to_string();
    let several = ["m", "n", "o"].map(|m| warning(&manifest, "src/lib.rs", m));
    // Two packages of no common workspace: a run for each, and its pedantic pass.
    let (_, mut calls) = asked(&top, &changed, &several, &names(&top.join(ROOT)));
    calls.sort();
    let call = |m: &str| format!("locate-project --workspace --manifest-path {m}");
    assert_eq!(calls, [call(ROOT), call(ROOT), call(MEMBER), call(MEMBER)]);
    let (_, calls) = asked(&top, &changed, &several, "exit 1");
    assert_eq!(calls.len(), 4, "nor again when it failed: {calls:?}");
}

#[test]
fn one_file_every_directory_names_needs_no_root() {
    let changed = ["src/lib.rs"];
    let (_dir, top) = checkout(&[ROOT, MEMBER], &changed);
    // Out past the file system's root from any of them, and down to the same file.
    let own = top.join("src/lib.rs").display().to_string();
    let file = format!("{}{}", "../".repeat(40), own.trim_start_matches('/'));
    let (placed, calls) = member(&top, &changed, &file, "exit 1");
    assert_eq!(placed, at("src/lib.rs"));
    assert!(calls.is_empty(), "{calls:?}");
}

#[test]
fn a_path_module_is_not_taken_for_a_file_its_name_only_collapses_to() {
    // What rustc names the module `#[path = "../../../src/x.rs"]` of `crates/a/src/lib.rs`: from
    // the member's own directory it collapses to the member's `src/x.rs`, and leads nowhere.
    let (file, theirs, roots) = (
        "crates/a/src/../../../src/x.rs",
        "crates/a/src/x.rs",
        "src/x.rs",
    );
    for (changed, unchanged, placed) in [(theirs, roots, NOWHERE), (roots, theirs, at(roots))] {
        let (_dir, top) = checkout(&[ROOT, MEMBER, unchanged], &[changed]);
        // Only one file is there under that name, so it is placed with no root from cargo.
        let (got, calls) = member(&top, &[changed], file, "exit 1");
        assert_eq!(got, placed, "{changed} changed");
        assert!(calls.is_empty(), "{calls:?}");
    }
}

#[test]
fn cargo_is_asked_inside_the_dev_shell_past_what_its_hook_prints() {
    let r = gate_of(&World {
        files: &["flake.nix", "src/Cargo.toml"],
        nix: Some((HAS_SHELL, "echo 'entering { the shell'")),
        build: r#"d=$(pwd -P); case "$1" in
  clippy) printf '{"reason":"compiler-message","manifest_path":"%s/src/Cargo.toml","message":{"level":"warning","code":null,"message":"m","spans":[{"file_name":"Cargo.toml","line_start":1,"is_primary":true}]}}\n' "$d" ;;
  *) printf '{"root":"%s/Cargo.toml"}\n' "$d" ;;
esac"#,
        ..world()
    });
    assert_eq!(r.track().status, Status::Pass, "{:?}", r.gate);
    let call = format!("{DEVELOP} cargo locate-project --workspace --manifest-path src/Cargo.toml");
    let asked = r.nix.lines().filter(|l| **l == call).count();
    assert_eq!(asked, 2, "each pass asks: {}", r.nix);
    assert!(!r.notes().contains("warning(s)"), "{}", r.notes());
}
