//! Crash-window integration tests for `craft review run` preflight degraded warnings (realm
//! @nick/craft, node #996): an inconclusive probe persists its warning before any task runs, so a
//! hard stop (`SIGKILL`) after a valid answer lands on disk still retains the warning on resume
//! even when the resumed run's probe succeeds.

use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use super::common;
use super::fixture::{Bench, signal, wait_until};

const WARNING: &str = "preflight: Codex's own model could not be checked before its first task";

/// Writes a clean valid review answer for the first pending task during the crash window, and
/// answers each pending task on resume while recording its task id.
const REVIEW_HOST: &str = r"
import fs from 'node:fs';
const args = process.argv.slice(2);
const run = process.env.RUN_DIR;
const state = JSON.parse(fs.readFileSync(run + '/state.json', 'utf8'));
function answerFor(task) {
  const kind = typeof task.kind === 'string' ? task.kind : (task.kind && task.kind.kind) || '';
  if (kind === 'scout' || task.id.startsWith('scout-')) {
    return {lenses: ['errors'], isLibrary: false, securitySensitive: false, intent: 'check', churn: [], repoRules: [], notes: 'ok'};
  }
  const lens = task.lens || (task.kind && task.kind.lens) || task.id.split('-')[2] || 'errors';
  const out = {lens, findings: [], setAside: []};
  if (task.rubricFiles && task.rubricFiles.length) out.rubricRead = task.rubricFiles;
  return out;
}
if (process.env.CRASH_WINDOW === '1') {
  fs.mkdirSync(run + '/answers', {recursive: true});
  const pending = state.tasks.filter(t => t.state === 'pending');
  const chosen = pending.slice(0, 1);
  for (const t of chosen) {
    fs.writeFileSync(run + '/answers/' + t.id + '.json', JSON.stringify(answerFor(t)) + '\n');
  }
  fs.writeFileSync(process.env.OUT_DIR + '/answered.json', JSON.stringify(chosen.map(t => t.id)));
  process.exit(0);
}
const prompt = fs.readFileSync(0, 'utf8');
const pending = state.tasks.filter(t => t.state === 'pending');
const task = pending.find(t => {
  const lens = t.lens || (t.kind && t.kind.lens);
  return lens && prompt.includes('ASSIGNED LENS: **' + lens + '**');
}) || pending[0];
fs.appendFileSync(process.env.OUT_DIR + '/resumed-ids.txt', task.id + '\n');
const out = args[args.indexOf('-o') + 1];
fs.writeFileSync(out, JSON.stringify(answerFor(task)) + '\n');
";

const CODEX_SHIM: &str = r#"#!/bin/sh
case " $* " in
  *" --output-schema "*)
    if [ "$CRASH_WINDOW" = "1" ]; then
      node "$OUT_DIR/host.mjs" "$@"
      echo $$ > "$OUT_DIR/host-pid.tmp"
      mv "$OUT_DIR/host-pid.tmp" "$OUT_DIR/host-pid"
      touch "$OUT_DIR/ready"
      exec sleep 30
    fi
    exec node "$OUT_DIR/host.mjs" "$@"
    ;;
  *)
    cat > /dev/null
    echo probe >> "$OUT_DIR/probes"
    if [ "$PROBE_FAIL" = "1" ]; then
      echo boom >&2
      exit 1
    fi
    out=""
    prev=""
    for arg in "$@"; do
      if [ "$prev" = "-o" ]; then out="$arg"; fi
      prev="$arg"
    done
    if [ -n "$out" ]; then printf 'OK\n' > "$out"; fi
    exit 0
    ;;
esac
"#;

fn review_resume_cmd(bench: &Bench, run: &Path, out_dir: &Path) -> Command {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
    cmd.args([
        "review",
        "run",
        "--backend",
        "codex",
        "--events",
        "json",
        "--concurrency",
        "1",
        "--run",
    ])
    .arg(run)
    .arg("--host-bin")
    .arg(bench.bin.join("codex"))
    .arg("--craft-root")
    .arg(&checkout)
    .env("HOME", &bench.home)
    .env("RUN_DIR", run)
    .env("OUT_DIR", out_dir)
    .env("CRASH_WINDOW", "0")
    .env("PROBE_FAIL", "0")
    .env("CRAFT_CODE_GRAPH", "")
    .env_remove("CLAUDE_PLUGIN_ROOT")
    .env_remove("CRAFT_ROOT")
    .env_remove("CRAFT_MEMORY")
    .stdin(Stdio::null());
    cmd
}

fn start_and_sigkill(bench: &Bench, run: &Path, out_dir: &Path, inconclusive: bool) -> Vec<String> {
    std::fs::create_dir_all(out_dir).unwrap();
    std::fs::write(out_dir.join("host.mjs"), REVIEW_HOST).unwrap();
    common::write_executable(&bench.bin.join("codex"), CODEX_SHIM).unwrap();
    let mut child = bench
        .command("codex", false)
        .args(["--events", "json", "--concurrency", "1", "--run-dir"])
        .arg(run)
        .env("RUN_DIR", run)
        .env("OUT_DIR", out_dir)
        .env("CRASH_WINDOW", "1")
        .env("PROBE_FAIL", if inconclusive { "1" } else { "0" })
        .env_remove("CRAFT_MEMORY")
        .stdin(Stdio::null())
        .spawn()
        .unwrap();
    wait_until(
        "review task reached crash window",
        Duration::from_secs(20),
        || out_dir.join("ready").exists(),
    );
    signal(&child, "-KILL");
    let _status = child.wait().unwrap();
    if let Ok(pid) = std::fs::read_to_string(out_dir.join("host-pid")) {
        let _reaped = Command::new("kill").args(["-KILL", pid.trim()]).status();
    }
    assert_eq!(craft_step::noted::left(run).is_some(), inconclusive);
    let _removed = std::fs::remove_file(out_dir.join("probes"));
    serde_json::from_str(&std::fs::read_to_string(out_dir.join("answered.json")).unwrap()).unwrap()
}

fn assert_resumed_outcome(run: &Path, out: &Output, inconclusive: bool) {
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let state: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap();
    let report = std::fs::read_to_string(run.join("report.md")).unwrap();
    let has_event = stderr.lines().any(|line| {
        serde_json::from_str::<serde_json::Value>(line).is_ok_and(|e| {
            e.get("type").and_then(serde_json::Value::as_str) == Some("degraded")
                && e.get("note")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|s| s.contains(WARNING))
        })
    });
    assert_eq!(craft_step::noted::left(run), None);
    let degraded = state
        .get("degraded")
        .and_then(serde_json::Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let matches = degraded
        .iter()
        .filter(|n| n.as_str().is_some_and(|s| s.contains(WARNING)))
        .count();
    assert_eq!(matches, usize::from(inconclusive), "{state}");
    assert_eq!(
        stdout.contains("could not be checked"),
        inconclusive,
        "{stdout}"
    );
    assert_eq!(
        report.contains("could not be checked"),
        inconclusive,
        "{report}"
    );
    assert_eq!(has_event, inconclusive, "{stderr}");
}

fn run_review_sigkill_case(inconclusive: bool) {
    let bench = Bench::new();
    let run = bench.home.join("run");
    let out_dir = bench.home.join("out");
    let answered = start_and_sigkill(&bench, &run, &out_dir, inconclusive);
    let out = review_resume_cmd(&bench, &run, &out_dir).output().unwrap();
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let resumed_ids = std::fs::read_to_string(out_dir.join("resumed-ids.txt")).unwrap_or_default();
    for id in &answered {
        assert!(
            !resumed_ids.lines().any(|line| line == id),
            "{id} should have been accepted from disk on resume: {resumed_ids}"
        );
    }
    let probes = std::fs::read_to_string(out_dir.join("probes")).unwrap_or_default();
    assert_eq!(probes.lines().count(), 1, "{probes}");
    assert_resumed_outcome(&run, &out, inconclusive);
}

#[test]
fn review_preflight_warning_survives_sigkill_when_resume_probe_succeeds() {
    run_review_sigkill_case(true);
}

#[test]
fn review_clean_probe_produces_no_warning_across_sigkill_and_resume() {
    run_review_sigkill_case(false);
}
