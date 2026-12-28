#![expect(
    clippy::unwrap_used,
    reason = "test failures must fail the owning test"
)]
//! A triage resumed by `craft triage run --run` runs its tasks in the plugin root they last ran
//! in, named or not, and every resume line it gives names its latest command — even of a run an
//! older binary started (realm @nick/craft, nodes #855, #856).
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

use super::fixture::{Bench, read};

fn plugin() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../integrations/claude-code")
        .canonicalize()
        .unwrap()
}

/// `craft triage run` by `exe` on codex with `flags`, under the bench's HOME and no `CRAFT_ROOT`.
fn triage(b: &Bench, exe: &Path, mode: &str, flags: &[String]) -> Output {
    Command::new(exe)
        .args(["triage", "run", "--backend", "codex", "--no-preflight"])
        .args(["--events", "json"])
        .arg("--host-bin")
        .arg(b.path("host"))
        .args(flags)
        .env("HOME", b.path("home"))
        .env("FIXTURE", b.path(""))
        .env("MODE", mode)
        .env_remove("CRAFT_RUNS_DIR")
        .env_remove("CRAFT_ROOT")
        .env_remove("CLAUDE_CONFIG_DIR")
        .current_dir(b.path("caller"))
        .output()
        .unwrap()
}

fn words(w: &[&str]) -> Vec<String> {
    w.iter().map(|s| (*s).to_owned()).collect()
}

/// The flags that start a triage of the bench's report into its run directory.
fn started(b: &Bench) -> Vec<String> {
    let at = |p: &str| b.path(p).display().to_string();
    let (repo, report, run) = (at("repo"), at("report.md"), at("run"));
    words(&["--repo", &repo, "--report", &report, "--run-dir", &run])
}

/// The resume of the bench's run with `concurrency`.
fn resume_with(b: &Bench, concurrency: &str) -> String {
    format!(
        "craft triage run --backend codex --run '{}' --host-bin '{}' --concurrency '{concurrency}' --no-preflight",
        b.path("run").display(),
        b.path("host").display()
    )
}

/// A stop names `resume` in the command's own hint, and the state keeps what drives it, which
/// the step's stop line is told by (`craft_triage::step::halt`).
fn stopped_naming(b: &Bench, out: &Output, concurrency: &str) {
    b.expect(out, 1);
    let said = String::from_utf8_lossy(&out.stdout);
    let resume = resume_with(b, concurrency);
    assert!(
        said.contains(&format!("To resume it: `{resume}`.")),
        "{said}"
    );
    assert!(!said.contains("submit"), "{said}");
    let state = read(&b.path("run/state.json"));
    assert_eq!(
        state.pointer("/args/driven"),
        Some(
            &json!({"backend": "codex", "flags": [["--host-bin", b.path("host")], ["--concurrency", concurrency]], "switches": ["--no-preflight"]})
        )
    );
}

#[test]
fn every_resume_runs_in_the_saved_root_and_names_its_own_command() {
    let b = Bench::new();
    let exe = crate::fetched::fetched(&b.path(""));
    let root = plugin();
    let mut first = started(&b);
    first.extend(words(&[
        "--craft-root",
        root.to_str().unwrap(),
        "--concurrency",
        "1",
    ]));
    stopped_naming(&b, &triage(&b, &exe, "limit", &first), "1");
    let state = read(&b.path("run/state.json"));
    assert_eq!(state["args"]["craftRoot"], json!(root));
    // No root named and none above the binary: the one the tasks ran in.
    let run = b.path("run").display().to_string();
    let again = words(&["--run", &run, "--concurrency", "2"]);
    stopped_naming(&b, &triage(&b, &exe, "limit", &again), "2");
    // A run an older binary started, which kept no command: this one names its own.
    let mut state: Value = read(&b.path("run/state.json"));
    state["args"].as_object_mut().unwrap().remove("driven");
    std::fs::write(b.path("run/state.json"), state.to_string()).unwrap();
    let third = words(&["--run", &run, "--concurrency", "3"]);
    stopped_naming(&b, &triage(&b, &exe, "limit", &third), "3");
    b.expect(&triage(&b, &exe, "ok", &third), 0);
}

/// A saved root that is gone is passed over for the one above the binary, and the run notes it;
/// stderr names the root in use.
#[test]
fn a_resume_whose_saved_root_is_gone_notes_the_root_it_ran_in() {
    let b = Bench::new();
    let exe = Path::new(env!("CARGO_BIN_EXE_craft"));
    b.expect(&triage(&b, exe, "limit", &started(&b)), 1);
    let gone = b.path("gone/craft");
    let mut state: Value = read(&b.path("run/state.json"));
    state["args"]["craftRoot"] = json!(gone);
    std::fs::write(b.path("run/state.json"), state.to_string()).unwrap();
    let run = b.path("run").display().to_string();
    let out = triage(&b, exe, "limit", &words(&["--run", &run]));
    b.expect(&out, 1);
    let root = plugin();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains(&format!("craft plugin root: {}", root.display())),
        "{stderr}"
    );
    let state = read(&b.path("run/state.json"));
    let note = format!(
        "this resume ran its tasks in the craft plugin root {}, not {} its start saved: it is no longer a craft plugin root",
        root.display(),
        gone.display()
    );
    assert_eq!(state["notes"], json!([note]), "{state}");
    assert_eq!(state["args"]["craftRoot"], json!(root));
}

/// A triage whose saved root became the developer plugin goes on, with no flag, in the installed
/// copy that holds the review, and says it moved.
#[cfg(unix)]
#[test]
fn a_resume_leaves_a_saved_root_without_the_review_for_the_installed_copy() {
    let b = Bench::new();
    let exe = crate::fetched::fetched(&b.path(""));
    let saved = crate::moved::developer(&b.path("developer"));
    let mut first = started(&b);
    first.extend(words(&["--craft-root", saved.to_str().unwrap()]));
    b.expect(&triage(&b, &exe, "limit", &first), 1);
    let state = read(&b.path("run/state.json"));
    assert_eq!(state["args"]["craftRoot"], json!(saved), "named, so taken");
    let copy = crate::moved::installed(&b.path("home"));
    let run = b.path("run").display().to_string();
    b.expect(&triage(&b, &exe, "limit", &words(&["--run", &run])), 1);
    let state = read(&b.path("run/state.json"));
    assert_eq!(state["args"]["craftRoot"], json!(copy));
    let moved = crate::moved::note(&copy, &saved);
    assert_eq!(state["notes"], json!([moved]), "{state}");
}
