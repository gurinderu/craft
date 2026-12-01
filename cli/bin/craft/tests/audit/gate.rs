//! `craft audit start` runs the review's gate with the setup it is given: the reviewers' profiles
//! read from `~/.craft/projects` where the gate's own build is impossible, and the budget
//! `--gate-budget` names.

use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

use super::{Scratch, scratch};

/// `craft audit start` over `s` with `extra`, its tools found in `s.home/tools` first.
fn start(s: &Scratch, extra: &[&str]) -> Output {
    let path = format!(
        "{}:{}",
        s.home.join("tools").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let (repo, run) = (s.repo.display().to_string(), s.run.display().to_string());
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["audit", "start", "--cwd", &repo, "--run-dir", &run])
        .args(extra)
        .env("HOME", &s.home)
        .env("PATH", path)
        .env("CRAFT_CODE_GRAPH", "")
        .output()
        .unwrap()
}

fn tool(s: &Scratch, name: &str, script: &str) {
    let tools = s.home.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    crate::common::write_executable(&tools.join(name), &format!("#!/bin/sh\n{script}\n")).unwrap();
}

/// The first track of the gate the start kept in its state.
fn track(run: &Path) -> Value {
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap();
    state.pointer("/gate/tracks/0").cloned().unwrap_or_default()
}

#[test]
fn a_build_the_gate_could_not_make_reads_the_reviewers_profiles_under_craft_home() {
    let s = scratch(&["Cargo.toml", "src/lib.rs"]);
    // cargo ends with no compiler error: the build signal is unknown, and CI may stand for it.
    tool(
        &s,
        "cargo",
        "echo 'error: failed to get `serde` as a dependency' >&2\nexit 101",
    );
    // `~/.craft/projects` is a file, so a profile under it cannot be read: only a gate that reads
    // the reviewers' profiles there says so — one reading none, or another directory, would not.
    std::fs::create_dir_all(s.home.join(".craft")).unwrap();
    std::fs::write(s.home.join(".craft/projects"), "not a directory").unwrap();
    let out = start(&s, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let t = track(&s.run);
    assert_eq!(
        (t["profile"].as_str(), t["status"].as_str()),
        (Some("rust"), Some("unknown")),
        "{t}"
    );
    let notes = t["notes"].to_string();
    assert!(
        notes.contains("the review profile could not be read") && notes.contains(".craft/projects"),
        "{notes}"
    );
}

#[test]
fn the_gate_budget_bounds_the_gate_and_a_tool_it_cuts_leaves_the_track_unknown() {
    let s = scratch(&["flake.nix", "a.nix"]);
    tool(&s, "nix", "sleep 5");
    tool(&s, "statix", "exit 0");
    tool(&s, "deadnix", "exit 0");
    let out = start(&s, &["--gate-budget", "1"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let t = track(&s.run);
    assert_eq!(t["status"], "unknown", "{t}");
    let notes = t["notes"].to_string();
    assert!(
        notes.contains("hit the gate's time budget after"),
        "{notes}"
    );
}
