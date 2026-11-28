//! `gate-steps` as `main` runs it, over a copy of this repository's sources of record: the registry of xtask's own
//! checks reaches the check, so a check whose recipe and AGENTS.md row are dropped together still fails it. Runs the
//! real just, which these tests need on the path.

use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use super::super::{FAILED, PASSED, repo_gate_steps};

/// The files `gate-steps` reads, copied from this checkout; integrations/shared holds the checker names only.
fn sources() -> tempfile::TempDir {
    let (from, dir) = (crate::root(), tempfile::tempdir().unwrap());
    for rel in [
        "justfile",
        "package.json",
        ".github/workflows/ci.yml",
        "AGENTS.md",
    ] {
        let to = dir.path().join(rel);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(from.join(rel), to).unwrap();
    }
    let shared = dir.path().join("integrations/shared");
    fs::create_dir_all(&shared).unwrap();
    for entry in fs::read_dir(from.join("integrations/shared")).unwrap() {
        let name = entry.unwrap().file_name();
        if name.to_string_lossy().starts_with("check-") {
            fs::write(shared.join(name), "").unwrap();
        }
    }
    dir
}

fn run(root: &Path) -> (u8, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = repo_gate_steps(root, OsStr::new("just"), &mut out, &mut err).unwrap();
    (code, String::from_utf8(err).unwrap())
}

/// Removes the line holding `needle` from `rel`, failing when no line does.
fn drop_line(root: &Path, rel: &str, needle: &str) {
    let text = fs::read_to_string(root.join(rel)).unwrap();
    let kept: Vec<&str> = text.lines().filter(|l| !l.contains(needle)).collect();
    assert!(
        kept.len() < text.lines().count(),
        "{rel}: no line holds {needle}"
    );
    fs::write(root.join(rel), format!("{}\n", kept.join("\n"))).unwrap();
}

#[test]
fn the_repository_s_gate_is_complete_as_main_checks_it() {
    let dir = sources();
    let (code, err) = run(dir.path());
    assert_eq!((code, err.as_str()), (PASSED, ""));
}

/// Removes the gate recipe running `cargo xtask <name>`: from its `[group('gate')]` line through its command.
fn drop_recipe(root: &Path, name: &str) {
    let text = fs::read_to_string(root.join("justfile")).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    let run = lines
        .iter()
        .position(|l| {
            l.trim() == format!("cd cli && cargo xtask {name}")
                || l.trim()
                    .starts_with(&format!("cd cli && cargo xtask {name} "))
        })
        .unwrap_or_else(|| panic!("no recipe runs {name}"));
    let group = run
        .checked_sub(2)
        .filter(|g| lines[*g] == "[group('gate')]")
        .unwrap_or_else(|| panic!("{name}: no group line"));
    let kept: Vec<&str> = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| !(group..=run).contains(i))
        .map(|(_, l)| *l)
        .collect();
    fs::write(root.join("justfile"), format!("{}\n", kept.join("\n"))).unwrap();
}

/// Each of xtask's registered checks, dropped alone with its recipe and its AGENTS.md row, fails `gate-steps`.
#[test]
fn a_registered_check_dropped_with_its_recipe_and_its_row_fails_gate_steps_as_main_runs_it() {
    for (name, _) in crate::checks::CHECKS {
        let dir = sources();
        drop_recipe(dir.path(), name);
        drop_line(dir.path(), "AGENTS.md", &format!("`cargo xtask {name}"));
        let (code, err) = run(dir.path());
        assert_eq!(code, FAILED, "{name}");
        assert_eq!(
            err,
            format!("gate-steps: not a gate step and not excluded: xtask:{name}\n"),
            "{name}"
        );
    }
}
