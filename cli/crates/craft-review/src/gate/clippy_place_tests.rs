//! Which file a clippy warning is placed at, a stand-in cargo printing the names rustc was seen to
//! print: from the root of the workspace, above the checkout too, the `..` of a `#[path]` module
//! left in, or absolute. A name several directories hold: `gate/clippy_root_tests.rs`; one through a
//! symlink: `gate/clippy_link_tests.rs`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Value, json};

use super::tests::{git, setup, tool};
use super::{Status, run};
use crate::state::Track;

/// A checkout in a directory of its own, `sub` of the one returned, whose last commit adds
/// `changed`, one line each; `unchanged` were there before. `a -> b` among them is a symlink at `a`
/// to `b`.
pub(super) fn checkout(unchanged: &[&str], changed: &[&str]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path().join("sub");
    let write = |files: &[&str]| {
        for f in files {
            let (f, target) = f
                .split_once(" -> ")
                .map_or((*f, None), |(f, t)| (f, Some(t)));
            std::fs::create_dir_all(d.join(f).parent().unwrap()).unwrap();
            if let Some(target) = target {
                std::os::unix::fs::symlink(target, d.join(f)).unwrap();
                continue;
            }
            let text = if f.ends_with(".toml") {
                "[package]\n"
            } else {
                "pub fn f() {}\n"
            };
            std::fs::write(d.join(f), text).unwrap();
        }
    };
    std::fs::create_dir_all(&d).unwrap();
    git(&d, &["init", "-q", "-b", "main"]);
    write(unchanged);
    git(&d, &["add", "."]);
    git(&d, &["commit", "-qm", "init"]);
    write(changed);
    git(&d, &["add", "."]);
    git(&d, &["commit", "-qm", "feat: f"]);
    let top = crate::git::toplevel(&d).unwrap();
    (dir, top)
}

/// The warning `message` on line 1 of `file`, reported in the package of `manifest`.
pub(super) fn warning(manifest: &str, file: &str, message: &str) -> Value {
    json!({"reason": "compiler-message", "manifest_path": manifest,
        "message": {"level": "warning", "code": {"code": "clippy::x"}, "message": message,
        "spans": [{"file_name": file, "line_start": 1, "is_primary": true}]}})
}

/// The files the gate seeded and its Rust track's notes on unplaced warnings.
pub(super) type Placed = (Vec<String>, Vec<String>);

/// What the gate came to, over `changed` of the checkout at `top`, every clippy run, the pedantic
/// one too, printing each of `warnings`, and any other cargo call running `other`; and those calls,
/// one line each.
pub(super) fn asked(
    top: &Path,
    changed: &[&str],
    warnings: &[Value],
    other: &str,
) -> (Placed, Vec<String>) {
    let tools = tempfile::tempdir().unwrap();
    let out: Vec<String> = warnings.iter().map(|w| format!("{w}\n")).collect();
    let printed = tools.path().join("printed");
    std::fs::write(&printed, out.concat()).unwrap();
    let calls = tools.path().join("calls");
    let script = format!(
        "if [ \"$1\" != clippy ]; then\necho \"$*\" >> '{}'\n{other}\nexit\nfi\nwhile IFS= read -r l; do printf '%s\\n' \"$l\"; done < '{}'",
        calls.display(),
        printed.display()
    );
    tool(tools.path(), "cargo", &script);
    let run_dir = tempfile::tempdir().unwrap();
    let files = changed.iter().map(|f| (*f).to_owned()).collect();
    let (mut gate, seeds) = run(
        top,
        crate::git::Since::MergeBase("HEAD~1"),
        &[Track::new("rust", files)],
        &setup(tools.path(), Duration::from_secs(30)),
        run_dir.path(),
    );
    let track = gate.tracks.remove(0);
    assert_eq!(track.status, Status::Pass, "{track:?}");
    let mut at: Vec<String> = seeds
        .iter()
        .map(|s| s["file"].as_str().unwrap().to_owned())
        .collect();
    at.sort();
    at.dedup();
    let notes = track.notes.into_iter();
    let calls = std::fs::read_to_string(calls).unwrap_or_default();
    (
        (at, notes.filter(|n| n.contains("warning(s)")).collect()),
        calls.lines().map(str::to_owned).collect(),
    )
}

/// [`asked`] where one directory at most holds each name, so cargo is asked nothing more.
fn placed(top: &Path, changed: &[&str], warnings: &[Value]) -> Placed {
    let (placed, calls) = asked(top, changed, warnings, "exit 1");
    assert!(calls.is_empty(), "{calls:?}");
    placed
}

/// [`placed`] of one warning at `file` reported in the package `manifest` of the checkout.
pub(super) fn one(top: &Path, changed: &[&str], (manifest, file): (&str, &str)) -> Placed {
    let manifest = top.join(manifest).display().to_string();
    placed(top, changed, &[warning(&manifest, file, "m")])
}

pub(super) fn at(file: &str) -> Placed {
    (vec![file.to_owned()], Vec::new())
}

pub(super) const NOWHERE: Placed = (Vec::new(), Vec::new());

#[test]
fn a_file_named_from_a_workspace_root_above_the_checkout_is_placed() {
    let changed = ["src/lib.rs", "crates/a/src/lib.rs"];
    let (_dir, top) = checkout(&["Cargo.toml", "crates/a/Cargo.toml"], &changed);
    assert_eq!(
        one(&top, &changed, ("Cargo.toml", "sub/src/lib.rs")),
        at("src/lib.rs")
    );
    let below = ("crates/a/Cargo.toml", "sub/crates/a/src/lib.rs");
    assert_eq!(one(&top, &changed, below), at("crates/a/src/lib.rs"));
}

#[test]
fn a_path_module_named_through_its_parent_directory_is_placed() {
    let changed = ["x.rs"];
    let (_dir, top) = checkout(&["Cargo.toml", "src/lib.rs"], &changed);
    for file in ["src/../x.rs", "sub/src/../x.rs", "./x.rs"] {
        assert_eq!(
            one(&top, &changed, ("Cargo.toml", file)),
            at("x.rs"),
            "{file}"
        );
    }
}

#[test]
fn a_warning_in_an_unchanged_file_is_not_put_on_a_changed_one_of_the_same_tail() {
    let changed = ["crates/a/src/lib.rs"];
    let unchanged = ["Cargo.toml", "src/lib.rs", "crates/a/Cargo.toml"];
    let (_dir, top) = checkout(&unchanged, &changed);
    let found = one(&top, &changed, ("Cargo.toml", "src/lib.rs"));
    assert_eq!(found, NOWHERE);
}

#[test]
fn an_absolute_name_decides_itself_whether_or_not_the_file_is_there() {
    let changed = ["src/lib.rs"];
    let (_dir, top) = checkout(&["Cargo.toml"], &changed);
    let own = top.join("src/../src/lib.rs").display().to_string();
    assert_eq!(
        one(&top, &changed, ("Cargo.toml", &own)),
        at("src/lib.rs"),
        "the changed file"
    );
    let gone = ("Cargo.toml", "/rustc/0/library/src/lib.rs");
    assert_eq!(one(&top, &changed, gone), NOWHERE);
}

#[test]
fn backslashed_names_are_placed_as_slashed_ones() {
    let changed = ["crates/a/src/lib.rs"];
    let (_dir, top) = checkout(&["crates/a/Cargo.toml"], &changed);
    let manifest = top.join("crates/a/Cargo.toml").display().to_string();
    let w = warning(&manifest.replace('/', "\\"), r"src\lib.rs", "m");
    assert_eq!(placed(&top, &changed, &[w]), at("crates/a/src/lib.rs"));
}

#[test]
fn a_warning_with_no_package_named_is_placed_by_its_path_tail() {
    let changed = ["crates/a/src/lib.rs"];
    let (_dir, top) = checkout(&["crates/a/Cargo.toml"], &changed);
    let w = warning("", "src/lib.rs", "m");
    assert_eq!(placed(&top, &changed, &[w]), at("crates/a/src/lib.rs"));
}

#[test]
fn warnings_at_files_found_nowhere_are_counted_and_named_in_one_note() {
    let changed = ["src/lib.rs"];
    let (_dir, top) = checkout(&["Cargo.toml"], &changed);
    let manifest = top.join("Cargo.toml").display().to_string();
    // `lib.rs` is the changed file's tail, and no guess is made of it. The first is printed twice,
    // as `--all-targets` prints a library's warnings for its tests again, and the pedantic pass
    // prints them all once more.
    let printed = [
        ("lib.rs", "m"),
        ("lib.rs", "m"),
        ("lib.rs", "n"),
        ("gone/b.rs", "m"),
        ("gone/c.rs", "m"),
        ("src/lib.rs", "m"),
    ]
    .map(|(file, message)| warning(&manifest, file, message));
    let (seeded, notes) = placed(&top, &changed, &printed);
    assert_eq!(seeded, ["src/lib.rs"], "only the one whose file is there");
    let [note] = notes.as_slice() else {
        panic!("one note, not {notes:?}");
    };
    assert!(note.starts_with("clippy: 4 warning(s) "), "{note}");
    assert!(note.ends_with(": lib.rs, gone/b.rs, …"), "{note}");
}
