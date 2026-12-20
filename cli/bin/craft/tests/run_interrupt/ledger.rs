//! Crash-window integration tests for native task-attempt ledger durability (`#954`) and
//! pre-dispatch `prepare()` degraded notes (`#1051`).

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

use super::common;
use super::fixture::{Bench, signal, wait_until};

/// Stand-in Pi task handler: verifies `tasks.jsonl` already has a `launched` marker before doing
/// work, optionally writes a recoverable answer during a crash window, and on normal/resumed runs
/// emits a Pi `message_end` event carrying exact tokens and USD spend.
const PI_HOST: &str = r"
import fs from 'node:fs';
const run = process.env.RUN_DIR;
const outDir = process.env.OUT_DIR;
const state = JSON.parse(fs.readFileSync(run + '/state.json', 'utf8'));
const pending = state.tasks.filter(t => t.state === 'pending');

function readPrompt() {
  const args = process.argv.slice(2);
  const sep = args.indexOf('--');
  let msg = sep >= 0 ? (args[sep + 1] || '') : fs.readFileSync(0, 'utf8');
  const m = msg.match(/Read the file ([^ ]+) and do/);
  if (m && fs.existsSync(m[1])) {
    msg += '\n' + fs.readFileSync(m[1], 'utf8');
  }
  return msg;
}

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

const prompt = readPrompt();
const task = pending.find(t => {
  const lens = t.lens || (t.kind && t.kind.lens);
  return (t.promptFile && prompt.includes(t.promptFile)) || (lens && prompt.includes('ASSIGNED LENS: **' + lens + '**'));
}) || pending[0];

const ledgerPath = run + '/tasks.jsonl';
if (!fs.existsSync(ledgerPath)) {
  console.error('missing tasks.jsonl before task execution');
  process.exit(2);
}
const launches = fs.readFileSync(ledgerPath, 'utf8')
  .split('\n')
  .filter(Boolean)
  .map(l => JSON.parse(l))
  .filter(l => l.type === 'launched' && l.id === task.id);
if (launches.length === 0) {
  console.error('missing launched line for ' + task.id);
  process.exit(2);
}

const shouldCrash =
  process.env.CRASH_WINDOW === '1' &&
  (process.env.CRASH_ON_TYPED !== '1' || Boolean(task.consumerAgent || task.agentType));

if (shouldCrash) {
  if (process.env.WRITE_ANSWER === '1') {
    fs.mkdirSync(run + '/answers', {recursive: true});
    fs.writeFileSync(run + '/answers/' + task.id + '.json', JSON.stringify(answerFor(task)) + '\n');
  }
  fs.writeFileSync(outDir + '/killed-id.txt', task.id);
  fs.writeFileSync(outDir + '/hold', '1');
  process.exit(0);
}

fs.appendFileSync(outDir + '/ran-ids.txt', task.id + '\n');
const body = '```craft-answer\n' + JSON.stringify(answerFor(task)) + '\n```';
const event = {
  type: 'message_end',
  message: {
    role: 'assistant',
    provider: 'test',
    model: 'm',
    content: [{type: 'text', text: body}],
    usage: {input: 30, output: 20, cacheRead: 40, cacheWrite: 10, cost: {total: 0.25}},
  },
};
process.stdout.write(JSON.stringify(event) + '\n');
";

const PI_SHIM: &str = r#"#!/bin/sh
if [ "$1" = "--version" ]; then
  echo "pi 1.7.0"
  exit 0
fi
if [ "$CRASH_WINDOW" = "1" ]; then
  node "$OUT_DIR/host.mjs" "$@" || exit $?
  if [ -f "$OUT_DIR/hold" ]; then
    echo $$ > "$OUT_DIR/host-pid.tmp"
    mv "$OUT_DIR/host-pid.tmp" "$OUT_DIR/host-pid"
    touch "$OUT_DIR/ready"
    exec sleep 30
  fi
  exit 0
fi
exec node "$OUT_DIR/host.mjs" "$@"
"#;

fn checkout_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn pi_start_cmd(
    bench: &Bench,
    run: &Path,
    out_dir: &Path,
    craft_root: &Path,
    extra_lenses: Option<&str>,
) -> Command {
    let path = std::env::join_paths(std::iter::once(bench.bin.clone()).chain(
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()),
    ))
    .unwrap();
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
    cmd.args([
        "review",
        "run",
        "--backend",
        "pi",
        "--base",
        "origin/main",
        "--no-gate",
        "--no-recall",
        "--no-preflight",
        "--depth",
        "light",
        "--events",
        "json",
        "--concurrency",
        "1",
    ]);
    if let Some(extra) = extra_lenses {
        cmd.args(["--extra-lenses", extra]);
    }
    cmd.arg("--cwd")
        .arg(&bench.repo)
        .arg("--run-dir")
        .arg(run)
        .arg("--host-bin")
        .arg(bench.bin.join("pi"))
        .arg("--craft-root")
        .arg(craft_root)
        .env("HOME", &bench.home)
        .env("PATH", path)
        .env("RUN_DIR", run)
        .env("OUT_DIR", out_dir)
        .env("CRAFT_CODE_GRAPH", "")
        .env(crate::ours::MARK, &bench.mark)
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CRAFT_ROOT")
        .env_remove("CRAFT_MEMORY")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null());
    cmd
}

fn pi_resume_cmd(bench: &Bench, run: &Path, out_dir: &Path, craft_root: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_craft"));
    cmd.args([
        "review",
        "run",
        "--backend",
        "pi",
        "--no-preflight",
        "--events",
        "json",
        "--concurrency",
        "1",
        "--run",
    ])
    .arg(run)
    .arg("--host-bin")
    .arg(bench.bin.join("pi"))
    .arg("--craft-root")
    .arg(craft_root)
    .env("HOME", &bench.home)
    .env("RUN_DIR", run)
    .env("OUT_DIR", out_dir)
    .env("CRASH_WINDOW", "0")
    .env("WRITE_ANSWER", "0")
    .env("CRAFT_CODE_GRAPH", "")
    .env_remove("CLAUDE_PLUGIN_ROOT")
    .env_remove("CRAFT_ROOT")
    .env_remove("CRAFT_MEMORY")
    .stdin(Stdio::null());
    cmd
}

fn setup_pi_shim(bench: &Bench, out_dir: &Path) {
    std::fs::create_dir_all(out_dir).unwrap();
    std::fs::write(out_dir.join("host.mjs"), PI_HOST).unwrap();
    common::write_executable(&bench.bin.join("pi"), PI_SHIM).unwrap();
}

fn start_and_sigkill_pi(
    bench: &Bench,
    run: &Path,
    out_dir: &Path,
    craft_root: &Path,
    extra_lenses: Option<&str>,
    write_answer: bool,
    crash_on_typed: bool,
) -> String {
    setup_pi_shim(bench, out_dir);
    let mut child = pi_start_cmd(bench, run, out_dir, craft_root, extra_lenses)
        .env("CRASH_WINDOW", "1")
        .env("WRITE_ANSWER", if write_answer { "1" } else { "0" })
        .env("CRASH_ON_TYPED", if crash_on_typed { "1" } else { "0" })
        .spawn()
        .unwrap();
    wait_until(
        "pi task reached crash window",
        Duration::from_secs(20),
        || out_dir.join("ready").exists(),
    );
    signal(&child, "-KILL");
    let _status = child.wait().unwrap();
    if let Ok(pid) = std::fs::read_to_string(out_dir.join("host-pid")) {
        let _reaped = Command::new("kill").args(["-KILL", pid.trim()]).status();
    }
    std::fs::read_to_string(out_dir.join("killed-id.txt"))
        .unwrap()
        .trim()
        .to_owned()
}

fn retro_json(bench: &Bench) -> Vec<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["runs", "retro", "--json", "--store"])
        .arg(bench.home.join(".craft/runs"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "retro failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn tasks_json(run: &Path) -> Vec<Value> {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["runs", "tasks", "--json", "--run"])
        .arg(run)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "runs tasks failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn expect_ok(out: &Output) {
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn recovered_answer_after_sigkill_keeps_unmatched_launch_and_marks_retro_partial() {
    let bench = Bench::new();
    let run = bench.home.join("run");
    let out_dir = bench.home.join("out");
    let root = checkout_root();
    let killed = start_and_sigkill_pi(&bench, &run, &out_dir, &root, None, true, false);

    let before = craft_step::ledger::read(&run).unwrap();
    let unmatched = craft_step::ledger::unmatched_launches(&before.lines);
    assert_eq!(unmatched.len(), 1, "{:?}", before.lines);
    assert_eq!(unmatched[0].id, killed);

    let out = pi_resume_cmd(&bench, &run, &out_dir, &root)
        .output()
        .unwrap();
    expect_ok(&out);

    let ran_ids = std::fs::read_to_string(out_dir.join("ran-ids.txt")).unwrap_or_default();
    assert!(
        !ran_ids.lines().any(|l| l == killed),
        "{killed} should be accepted from disk without replay: {ran_ids}"
    );

    let retro = retro_json(&bench);
    let kind = retro.iter().find(|l| l["section"] == "kind").unwrap();
    assert_eq!(
        (&kind["priced"], &kind["unpriced"]),
        (&json!(0), &json!({"partial": 1})),
        "{kind}"
    );
    let price = retro.iter().find(|l| l["section"] == "price").unwrap();
    assert_eq!(
        (&price["by"], &price["why"], &price["usd"]),
        (&Value::Null, &json!("partial"), &Value::Null),
        "{price}"
    );

    let rows = tasks_json(&run);
    let row = rows.iter().find(|r| r["id"] == killed).unwrap();
    assert_eq!(
        (&row["attempts"], &row["tokens"], &row["costUsd"]),
        (&json!(1), &Value::Null, &Value::Null),
        "{row}"
    );
}

#[test]
fn retry_after_sigkill_marks_retro_partial_instead_of_presenting_retry_as_complete() {
    let bench = Bench::new();
    let run = bench.home.join("run");
    let out_dir = bench.home.join("out");
    let root = checkout_root();
    let killed = start_and_sigkill_pi(&bench, &run, &out_dir, &root, None, false, false);

    let out = pi_resume_cmd(&bench, &run, &out_dir, &root)
        .output()
        .unwrap();
    expect_ok(&out);

    let ran_ids = std::fs::read_to_string(out_dir.join("ran-ids.txt")).unwrap_or_default();
    assert!(
        ran_ids.lines().any(|l| l == killed),
        "{killed} should have been retried after crash without answer: {ran_ids}"
    );

    let retro = retro_json(&bench);
    let kind = retro.iter().find(|l| l["section"] == "kind").unwrap();
    assert_eq!(
        (&kind["priced"], &kind["unpriced"]),
        (&json!(0), &json!({"partial": 1})),
        "{kind}"
    );
    let price = retro.iter().find(|l| l["section"] == "price").unwrap();
    assert_eq!(
        (&price["by"], &price["why"], &price["usd"]),
        (&Value::Null, &json!("partial"), &Value::Null),
        "{price}"
    );

    let rows = tasks_json(&run);
    let row = rows.iter().find(|r| r["id"] == killed).unwrap();
    assert_eq!(
        (&row["attempts"], &row["tokens"], &row["costUsd"]),
        (&json!(2), &Value::Null, &Value::Null),
        "{row}"
    );
}

#[test]
fn control_uninterrupted_pi_run_prices_completely_from_ledger() {
    let bench = Bench::new();
    let run = bench.home.join("run");
    let out_dir = bench.home.join("out");
    let root = checkout_root();
    setup_pi_shim(&bench, &out_dir);

    let out = pi_start_cmd(&bench, &run, &out_dir, &root, None)
        .env("CRASH_WINDOW", "0")
        .env("WRITE_ANSWER", "0")
        .output()
        .unwrap();
    expect_ok(&out);

    let read = craft_step::ledger::read(&run).unwrap();
    assert!(
        craft_step::ledger::unmatched_launches(&read.lines).is_empty(),
        "{:?}",
        read.lines
    );

    let retro = retro_json(&bench);
    let kind = retro.iter().find(|l| l["section"] == "kind").unwrap();
    assert_eq!(
        (&kind["priced"], &kind["ledger"], &kind["unpriced"]),
        (&json!(1), &json!(1), &json!({})),
        "{kind}"
    );
    let price = retro.iter().find(|l| l["section"] == "price").unwrap();
    assert_eq!(
        (&price["by"], &price["why"]),
        (&json!("ledger"), &Value::Null)
    );
    assert!(price["usd"].as_f64().is_some_and(|u| u > 0.0), "{price}");
}

fn write_consumer_agent(repo: &Path) {
    let dir = repo.join(".claude/agents");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("my-reviewer.md"),
        "---\nname: my-reviewer\ndescription: Reviews code.\ntools: Read\n---\nReview carefully.\n",
    )
    .unwrap();
}

fn run_prepare_sigkill_case(missing_body: bool) {
    let bench = Bench::new();
    let run = bench.home.join("run");
    let out_dir = bench.home.join("out");
    let root = checkout_root();
    if !missing_body {
        write_consumer_agent(&bench.repo);
    }

    let killed = start_and_sigkill_pi(
        &bench,
        &run,
        &out_dir,
        &root,
        Some("my-reviewer"),
        true,
        true,
    );
    let _cleared = std::fs::remove_file(out_dir.join("ran-ids.txt"));
    assert_eq!(
        craft_step::noted::left(&run).is_some(),
        missing_body,
        "prepare() degraded note must be on disk before task runs"
    );

    // Ensure the agent body is present before resume; the killed task's answer lands from disk
    // without re-running `prepare()` for it.
    write_consumer_agent(&bench.repo);
    let out = pi_resume_cmd(&bench, &run, &out_dir, &root)
        .output()
        .unwrap();
    expect_ok(&out);

    let ran_ids = std::fs::read_to_string(out_dir.join("ran-ids.txt")).unwrap_or_default();
    assert!(
        !ran_ids.lines().any(|l| l == killed),
        "{killed} should have been accepted from disk on resume: {ran_ids}"
    );
    assert_eq!(craft_step::noted::left(&run), None);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("state.json")).unwrap()).unwrap();
    let report = std::fs::read_to_string(run.join("report.md")).unwrap();
    let marker = "whose prompt body the pi driver did not find";
    let degraded = state
        .get("degraded")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let state_matches = degraded
        .iter()
        .filter(|n| n.as_str().is_some_and(|s| s.contains(marker)))
        .count();
    let event_matches = stderr
        .lines()
        .filter(|line| {
            serde_json::from_str::<Value>(line).is_ok_and(|e| {
                e.get("type").and_then(Value::as_str) == Some("degraded")
                    && e.get("note")
                        .and_then(Value::as_str)
                        .is_some_and(|s| s.contains(marker))
            })
        })
        .count();

    assert_eq!(state_matches, usize::from(missing_body), "{state}");
    assert_eq!(event_matches, usize::from(missing_body), "{stderr}");
    assert_eq!(stdout.contains(marker), missing_body, "{stdout}");
    assert_eq!(report.contains(marker), missing_body, "{report}");
}

#[test]
fn prepare_degraded_note_survives_sigkill_after_answer_and_replays_on_resume() {
    run_prepare_sigkill_case(true);
}

#[test]
fn prepare_clean_control_produces_no_degraded_note_across_sigkill_and_resume() {
    run_prepare_sigkill_case(false);
}
