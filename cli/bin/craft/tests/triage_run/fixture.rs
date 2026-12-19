#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
use crate::stream::no_event;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// The triage's result: the stream's last event.
pub fn result(out: &Output) -> Value {
    crate::last_event::last_event(out, "triage_result")
}

pub struct Bench(tempfile::TempDir);

pub fn read(path: &Path) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

impl Bench {
    pub fn new() -> Self {
        let b = Self(tempfile::tempdir().unwrap());
        for dir in ["home", "repo", "caller"] {
            std::fs::create_dir_all(b.path(dir)).unwrap();
        }
        std::fs::write(b.path("report.md"), "No findings.").unwrap();
        std::fs::write(b.path("host.mjs"), HOST).unwrap();
        crate::common::write_executable(
            &b.path("host"),
            "#!/bin/sh\nexec node \"$FIXTURE/host.mjs\" \"$@\"\n",
        )
        .unwrap();
        b
    }

    pub fn path(&self, p: &str) -> PathBuf {
        self.0.path().join(p)
    }

    pub fn command(&self, backend: &str, mode: &str) -> Command {
        let mut c = self.preflighted(backend, mode);
        c.arg("--no-preflight");
        c
    }

    /// [`Self::command`] with each model tried before its first task, as a run is by default.
    pub fn preflighted(&self, backend: &str, mode: &str) -> Command {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../..")
            .canonicalize()
            .unwrap();
        let mut c = Command::new(env!("CARGO_BIN_EXE_craft"));
        c.args([
            "triage",
            "run",
            "--backend",
            backend,
            "--events",
            "json",
            "--concurrency",
            "1",
        ])
        .arg("--host-bin")
        .arg(self.path("host"))
        .arg("--craft-root")
        .arg(root)
        .env("HOME", self.path("home"))
        .env("USERPROFILE", self.path("home"))
        .env("FIXTURE", self.0.path())
        .env("MODE", mode)
        .env_remove("CRAFT_RUNS_DIR")
        .env_remove("CRAFT_ROOT")
        .env_remove("CRAFT_MEMORY")
        .current_dir(self.path("caller"));
        c
    }

    /// `craft triage run` over this bench's repository and report, a new run.
    pub fn new_run(&self, backend: &str, mode: &str) -> Command {
        let mut c = self.command(backend, mode);
        c.arg("--repo")
            .arg(self.path("repo"))
            .arg("--report")
            .arg(self.path("report.md"))
            .arg("--run-dir")
            .arg(self.path("run"));
        c
    }

    pub fn start(&self, backend: &str, mode: &str) -> Output {
        self.new_run(backend, mode).output().unwrap()
    }

    pub fn resume(&self, backend: &str, mode: &str) -> Output {
        self.command(backend, mode)
            .arg("--run")
            .arg(self.path("run"))
            .output()
            .unwrap()
    }

    /// `craft triage run --delegate` over this bench's repository, a new run: each task comes back
    /// on the stream for the test to answer on stdin, and no host runs.
    pub fn delegated(&self, backend: &str, mode: &str) -> Command {
        let mut c = self.new_run(backend, mode);
        c.args(["--delegate", "--agents", "review-task"]);
        c
    }

    /// The run ended with `code`, and nothing of the event stream reached its stdout: the answer's
    /// alone (realm @nick/craft, node #690).
    pub fn expect(&self, out: &Output, code: i32) {
        assert_eq!(
            out.status.code(),
            Some(code),
            "fixture={}\nstdout={}\nstderr={}",
            self.0.path().display(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        no_event("stdout", &String::from_utf8_lossy(&out.stdout));
    }

    /// The result of a run that was made: the stream's last event, and its `run` is this bench's.
    pub fn made(&self, out: &Output) -> Value {
        let result = result(out);
        assert_eq!(
            result.get("run"),
            Some(&serde_json::json!(self.path("run")))
        );
        result
    }

    pub fn calls(&self) -> Vec<Value> {
        std::fs::read_to_string(self.path("calls"))
            .unwrap_or_default()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    pub fn index(&self) -> Vec<String> {
        std::fs::read_to_string(self.path("home/.craft/runs/index.jsonl"))
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }
}

const HOST: &str = r#"
import fs from 'node:fs';
const args = process.argv.slice(2);
const at = process.env.FIXTURE;
const mode = process.env.MODE;
fs.appendFileSync(at + '/calls', JSON.stringify({cwd: process.cwd(), args}) + '\n');
if (args[0] === '--version') { console.log('opencode v2.2.7'); process.exit(0); }
if (args[0] === 'serve') { console.log('server listening on http://127.0.0.1:42442'); await new Promise(() => {}); }
if (args[0] === 'debug') { console.log('[{"id":"review-task"},{"id":"memory-recall"}]'); process.exit(0); }
if (args[0] === 'agent' && args[1] === 'list') { console.log('review-task (primary)'); process.exit(0); }
if (args[0] === 'run' && args[1] === '--help') { console.log('--agent --format --title --model --variant'); process.exit(0); }
const RUN = at + '/run';
// `LOSE` takes from the binary what its next submit needs, so the step's response is lost: the
// run's lock (`lock`), or the save of its state (`save`); the run as it stands is left readable.
const lose = process.env.LOSE;
if (lose && fs.existsSync(RUN + '/state.json')) {
  if (lose === 'lock') { fs.rmSync(RUN + '/host-observed.lock', {force: true}); fs.mkdirSync(RUN + '/host-observed.lock', {recursive: true}); }
  if (lose === 'save') fs.mkdirSync(RUN + '/state.json.tmp', {recursive: true});
}
if (mode === 'limit') { console.error("You've hit your usage limit. Try again in 3 hours."); process.exit(1); }
const codex = args.includes('exec');
const opencode = args[0] === 'run';
const output = codex ? args[args.indexOf('-o') + 1] : '';
const agy = args.includes('--json-schema');
const message = agy ? JSON.parse(fs.readFileSync(0, 'utf8')).message.content
  : codex || opencode ? fs.readFileSync(0, 'utf8') : args.at(-1);
// A task on craft's own agent (the memory recall's) carries its prompt in the message, not a file.
const file = /^Read the file (.+?) and do/s.exec(message);
const prompt = agy || codex || !file ? message : fs.readFileSync(file[1], 'utf8');
const state = JSON.parse(fs.readFileSync(at + '/run/state.json', 'utf8'));
const task = state.tasks.find(t => t.state === 'pending');
const plan = task.kind === 'plan';
if ((mode === 'missing' && !plan) || (mode === 'plan-fails' && plan)) process.exit(1);
if (mode === 'provider-error' && !plan) { console.error('ERROR: We’re currently experiencing high demand, which may cause temporary errors.'); process.exit(1); }
let value = {source: 'review', findings: []};
const full = mode === 'nonempty' || mode === 'unjudged';
if (task.kind === 'gatherReport') {
  if (!prompt.includes(state.args.report)) throw new Error('report path missing from prompt');
  if (!fs.readFileSync(state.args.report, 'utf8').includes('No findings.')) throw new Error('report is unreadable');
}
if (full && task.kind.startsWith('gather')) {
  const pr = task.kind === 'gatherPr';
  value = {source: pr ? 'github-pr' : 'review', findings: [{severity: 'Medium', title: 'test finding', location: 'src/a.rs:1', detail: 'wrong condition', proposed_fix: 'invert condition', thread_id: pr ? 'thread-17' : ''}]};
} else if (task.kind === 'recall') value = {backend: 'none', why: 'pinned backend unavailable: mcp test store; host has no MCP', decisions: [], queryError: 'MCP unavailable'};
else if (task.kind === 'validate') {
  if (mode === 'unjudged') process.exit(1);
  value = {stable_id: task.finding, verdict: 'accept', reason: 'observed condition', fix_pointer: 'fix condition', premise_checked: state.args.pr ? 'git show main:src/a.rs' : 'src/a.rs:1', noise_class: state.args.pr ? 1 : 0, severity: 'Medium'};
} else if (plan) value = {plan_markdown: 'BODY', summary: 'SUM', ledger: state.tasks.filter(t => t.kind === 'validate').map(t => ({stable_id: t.finding, verdict: 'accept', reason: 'observed condition'}))};
const answer = mode === 'malformed' && !plan ? '{bad'
  : JSON.stringify(value);
if (agy) console.log(JSON.stringify({event: 'result', result: {status: 'SUCCESS', structured_output: value}}));
else if (codex) fs.writeFileSync(output, answer);
else if (opencode) console.log(JSON.stringify({type: 'text', part: {id: 'p', text: '```craft-answer\n' + answer + '\n```'}}));
else console.log('```craft-answer\n' + answer + '\n```');
"#;
