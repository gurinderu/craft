//! A stopping signal during `agy models` lookup in `craft review run` (realm @nick/craft,
//! node #1050): kills the lookup's process group and exits with the signal's code BEFORE
//! `pinned::refusal_in`, BEFORE `start`, and BEFORE `--run --comment` publication.

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use super::common;
use super::fixture::{Bench, all_gone, marked_running, signal, wait_until};

/// A stand-in `agy` that hangs with a grandchild on `models`, and writes `unexpected` if invoked
/// for anything else.
const HANGING_AGY_MODELS: &str = r#"#!/bin/sh
if [ "$1" = "models" ]; then
  sleep 300 &
  echo $! > "$(dirname "$0")/grandchild"
  echo $$ > "$(dirname "$0")/pid.tmp"
  mv "$(dirname "$0")/pid.tmp" "$(dirname "$0")/pid"
  wait
fi
echo "$@" > "$(dirname "$0")/unexpected"
exit 1
"#;

fn agy_command(bench: &Bench) -> Command {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let path = std::env::join_paths(std::iter::once(bench.bin.clone()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
    cmd.env("CRAFT_CODE_GRAPH", "")
        .args([
            "review",
            "run",
            "--backend",
            "agy",
            "--models",
            "claude-opus-4-6-thinking",
            "--base",
            "origin/main",
            "--no-gate",
            "--depth",
            "light",
            "--cwd",
        ])
        .arg(&bench.repo)
        .arg("--host-bin")
        .arg(bench.bin.join("agy"))
        .arg("--craft-root")
        .arg(&checkout)
        .env("HOME", &bench.home)
        .env("PATH", path)
        .env(super::ours::MARK, &bench.mark)
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .env_remove("CRAFT_MEMORY")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

fn stop_during_models(bench: &Bench, cmd: &mut Command) -> (Output, String) {
    let craft = cmd.spawn().unwrap();
    wait_until("agy models started", Duration::from_secs(15), || {
        bench.bin.join("pid").exists()
    });
    marked_running(bench, &["pid", "grandchild"]);
    let stopped = Instant::now();
    signal(&craft, "-TERM");
    let out = craft.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stopped.elapsed() < Duration::from_secs(10),
        "{:?}\n{stdout}\n{stderr}",
        stopped.elapsed()
    );
    assert_eq!(out.status.code(), Some(143), "{stdout}\n{stderr}");
    assert!(
        stdout.contains("INCOMPLETE — review run was stopped by a signal (exit 143). Nothing ran."),
        "{stdout}"
    );
    all_gone(bench, &["pid", "grandchild"]);
    (out, stdout)
}

#[test]
fn sigterm_during_agy_models_exits_with_signal_before_refusal_and_start() {
    for pinned in [true, false] {
        let bench = Bench::new();
        common::write_executable(&bench.bin.join("agy"), HANGING_AGY_MODELS).unwrap();
        let run = bench.home.join("run");
        let mut cmd = agy_command(&bench);
        cmd.arg("--run-dir").arg(&run);
        if pinned {
            cmd.env("CRAFT_MEMORY", "mcp test store");
        } else {
            cmd.arg("--no-recall");
        }
        let (_out, stdout) = stop_during_models(&bench, &mut cmd);
        assert!(
            !stdout.contains("pinned to"),
            "pinned={pinned}: must not reach pinned::refusal_in: {stdout}"
        );
        assert!(
            !bench.bin.join("unexpected").exists(),
            "no host task may run"
        );
        assert!(!run.exists(), "start must not create a run directory");
        assert!(!bench.home.join(".craft/runs/cli").exists());
        assert!(!bench.home.join(".craft/runs/index.jsonl").exists());
    }
}

#[test]
fn sigterm_during_agy_models_exits_with_signal_before_comment_publish() {
    let bench = Bench::new();
    common::write_executable(&bench.bin.join("agy"), HANGING_AGY_MODELS).unwrap();
    common::write_executable(
        &bench.bin.join("gh"),
        "#!/bin/sh\necho \"$@\" > \"$(dirname \"$0\")/gh-called\"\nexit 0\n",
    )
    .unwrap();
    let run = bench.home.join("existing-run");
    std::fs::create_dir_all(&run).unwrap();
    let state_path = run.join("state.json");
    std::fs::write(&state_path, "{}\n").unwrap();

    let mut cmd = agy_command(&bench);
    cmd.arg("--run").arg(&run).arg("--comment");
    let (_out, stdout) = stop_during_models(&bench, &mut cmd);
    assert!(
        !stdout.contains("publication"),
        "must not enter --comment publication: {stdout}"
    );
    assert!(!bench.bin.join("gh-called").exists(), "gh must not run");
    assert_eq!(std::fs::read_to_string(&state_path).unwrap(), "{}\n");
}
