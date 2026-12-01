//! A review start whose first page named its run, recovered through status and not finished: the
//! JavaScript driver files its INCOMPLETE fallback record through the real logger, the run's later
//! resume files its own through the replay of the binary's filing, and the freshly built CLI must
//! read the two as one run (realm @nick/craft, nodes #761, #768). Node and git are CI prerequisites.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::path::Path;
use std::process::Command;

const FILE: &str = r"
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import {spawnSync} from 'node:child_process';
const load = name => import(pathToFileURL(path.join(process.env.ROOT, 'integrations/shared', name)));
const {runCliReview} = await load('cli-review-steps.mjs');
const {asBinaryFiling, asLogger} = await load('logger-replay.mjs');
const home = process.env.HOME;
const repo = path.join(home, 'repo');
const store = path.join(home, 'store');
const run = path.join(home, 'run');
for (const d of [repo, store, run]) fs.mkdirSync(d, {recursive: true});
const git = args => {
  const out = spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', '-c', 'commit.gpgsign=false', ...args], {cwd: repo, encoding: 'utf8'});
  assert.equal(out.status, 0, out.stderr);
  return out.stdout.trim();
};
git(['init', '-q', '-b', 'feat/x']);
fs.writeFileSync(path.join(repo, 'lib.rs'), 'pub fn f() {}\n');
git(['add', 'lib.rs']);
git(['commit', '-q', '-m', 'a']);
const head = git(['rev-parse', 'HEAD']);
const version = JSON.parse(fs.readFileSync(path.join(process.env.ROOT, 'integrations/claude-code/.claude-plugin/plugin.json'), 'utf8')).version;

const step = JSON.stringify({run, done: false, tasks: []});
const status = {run, phase: 'verify', done: false, filing: {record: 'none', recordFile: '', finished: null, pending: 0}};
const ran = stdout => ({exitCode: 0, stdout, stderr: ''});
const script = {
  'step:locate': ran('root=/opt/plugin\n'),
  'step:start': ran(`craft-out ${run} ${step.length} 0 5\n${step.slice(0, 5)}\ncraft-page 5\n`),
  'step:start:page': {exitCode: 1, stdout: '', stderr: 'Permission for this action was denied. The command was not run.'},
  'step:status': ran(JSON.stringify(status)),
  'log-run': ({prompt}) => asLogger(prompt, repo, store),
};
const labels = [];
const answer = await runCliReview({
  args: {repo, craftBin: '/opt/craft'},
  phase() {}, log() {}, parallel: jobs => Promise.all(jobs.map(f => f())),
  agent: async (prompt, opts) => {
    labels.push(opts.label);
    const key = opts.label in script ? opts.label : opts.label.split(':')[0];
    const got = script[key];
    return typeof got === 'function' ? got({prompt: String(prompt)}) : (got ?? null);
  },
}, version);
assert.ok(labels.includes('step:status'), JSON.stringify(labels));
assert.ok(answer.includes(`craft:review run=${run}`), answer);

const resumed = {run, done: true, report: `${run}/report.md`, verdict: 'Block', line: 'Block', head, base: 'origin/main', findings: [], notRun: [],
  filing: {runDir: '', rejoin: false, lost: [], record: 'filed'}};
await asBinaryFiling([[resumed, 0]], {repo, store, craftVersion: version});
const verdicts = fs.readdirSync(store).filter(f => f.endsWith('.json')).map(f => JSON.parse(fs.readFileSync(path.join(store, f), 'utf8')).verdict);
assert.equal(verdicts.length, 2, JSON.stringify(verdicts));
assert.ok(verdicts.some(v => String(v).startsWith('INCOMPLETE')) && verdicts.includes('Block'), JSON.stringify(verdicts));
console.log(store);
";

fn craft(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_recovered_starts_fallback_record_folds_into_its_resumes_record() {
    let home = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    let out = Command::new("node")
        .args(["--input-type=module", "-e", FILE])
        .env("ROOT", root)
        .env("HOME", home.path())
        .current_dir(home.path())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let store = String::from_utf8(out.stdout).unwrap();
    let store = store.trim();
    assert!(craft(&["runs", "check", "--store", store]).contains("clean"));
    let stats = craft(&["runs", "stats", "--store", store, "--json"]);
    let rows: Vec<serde_json::Value> = stats
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(rows.len(), 1, "{stats}");
    let tally = &rows[0]["tally"];
    assert_eq!(
        tally["runs"], 1,
        "one run, its stopped part folded: {stats}"
    );
    assert_eq!(tally["verdicts"]["incomplete"], 0, "{stats}");
    assert_eq!(tally["verdicts"]["block"], 1, "{stats}");
}
