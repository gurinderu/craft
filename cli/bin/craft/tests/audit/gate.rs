//! `craft audit start` runs the review's gate with the setup `craft review start` gives it: where
//! the gate's own build is impossible, the reviewers' profiles under `~/.craft/projects` are read
//! for a CI map, and a project with none says so.

use std::process::Command;

use serde_json::Value;

use super::scratch;

#[test]
fn a_build_the_gate_could_not_make_reads_the_reviewers_profiles_for_a_ci_map() {
    let s = scratch(&["Cargo.toml", "src/lib.rs"]);
    let tools = s.home.join("tools");
    std::fs::create_dir_all(&tools).unwrap();
    // cargo ends with no compiler error: the build signal is unknown, and CI may stand for it.
    crate::common::write_executable(
        &tools.join("cargo"),
        "#!/bin/sh\necho 'error: failed to get `serde` as a dependency' >&2\nexit 101\n",
    )
    .unwrap();
    let path = format!(
        "{}:{}",
        tools.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let (repo, run) = (s.repo.display().to_string(), s.run.display().to_string());
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["audit", "start", "--cwd", &repo, "--run-dir", &run])
        .env("HOME", &s.home)
        .env("PATH", path)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(s.run.join("state.json")).unwrap()).unwrap();
    let track = &state["gate"]["tracks"][0];
    assert_eq!(
        (track["profile"].as_str(), track["status"].as_str()),
        (Some("rust"), Some("unknown")),
        "{state}"
    );
    let notes = track["notes"].to_string();
    assert!(notes.contains("no CI map in the review profile"), "{notes}");
}
