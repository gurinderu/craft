//! The Claude Code audit driver's actual commands through the freshly built CLI, an isolated run
//! store: an audit its submit stops on the usage limit files one INCOMPLETE record of that stop,
//! and the submits after it none more (realm @nick/craft, node #946). Node and Bash are CI
//! prerequisites.

use std::path::Path;
use std::process::Command;

/// The driver's commands, a fresh audit started in `$HOME/run`: what every script below runs first.
const SETUP: &str = r"
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import {spawnSync} from 'node:child_process';
const load = name => import(pathToFileURL(path.join(process.env.ROOT, 'integrations/shared', name)));
const {auditStart} = await load('cli-audit-commands.mjs');
const {stepCommands} = await load('cli-step-commands.mjs');
const {submit: auditSubmit} = stepCommands('audit');
const {withArgs} = await load('cli-step-args.mjs');
const {shq} = await load('plugin-script.mjs');
const bin = shq(process.env.CRAFT_BIN);
const home = process.env.HOME;
const run = path.join(home, 'run');
const repo = path.join(home, 'repo');
const read = file => JSON.parse(fs.readFileSync(file, 'utf8'));
const execute = command => spawnSync('bash', ['-c', command], {encoding: 'utf8'});
const ok = command => {
  const out = execute(command);
  assert.equal(out.status, 0, command + '\n' + out.stderr);
  return JSON.parse(out.stdout);
};
const git = (...args) => assert.equal(spawnSync('git', ['-C', repo, ...args]).status, 0, args.join(' '));
fs.mkdirSync(repo, {recursive: true});
git('init', '-q');
fs.writeFileSync(path.join(repo, 'tool.py'), 'x = 1\n');
git('add', '-A');
const submit = said => ok(auditSubmit(bin, run, said, {agents: 1, tokens: null}));
const store = path.join(home, '.craft', 'runs');
const incomplete = () => fs.readdirSync(store).filter(f => f.endsWith('.json')).map(f => read(path.join(store, f))).filter(r => r.verdict === 'INCOMPLETE');
const root = process.env.ROOT;
const args = JSON.stringify({repo, gate: false, dimensions: false, priorDecisions: []});
const first = ok(withArgs(auditStart(bin, '9.9.9', root, root) + ' --run-dir ' + shq(run), args));
assert.equal(first.done, false, JSON.stringify(first));
";

/// A submit stopping on the limit files its stop once; the submits after it none more.
const LIMITED: &str = r"
const limited = submit({limit: 'weekly limit'});
assert.ok(limited.stopped, JSON.stringify(limited));
assert.equal(limited.stopFiling.filed, true, JSON.stringify(limited));
assert.equal(read(limited.stopFiling.file).verdict, 'INCOMPLETE');
assert.equal(incomplete().length, 1);
// The limit said again on the run it holds is that stop: filed already.
const again = submit({limit: 'weekly limit'});
assert.equal(again.stopFiling.file, limited.stopFiling.file, JSON.stringify(again));
// The resume goes on, the stop's record standing; a plain submit after it files nothing either.
const resumed = submit({resume: true});
assert.equal(resumed.done, false, JSON.stringify(resumed));
assert.ok(resumed.stopFiling === undefined, JSON.stringify(resumed));
submit({});
assert.equal(incomplete().length, 1, JSON.stringify(incomplete()));
assert.equal(fs.readFileSync(path.join(store, 'index.jsonl'), 'utf8').trim().split('\n').length, 1);
";

/// A run held at a stop on the limit whose submit died before filing it — the state saved, no
/// record —: the resume files that stop before its step, once, and a resume after it none more
/// (realm @nick/craft, node #946).
const DIED_BEFORE_FILING: &str = r"
const state = path.join(run, 'state.json');
const held = read(state);
held.stopped = {cause: 'limit', text: 'weekly limit'};
fs.writeFileSync(state, JSON.stringify(held));
assert.ok(!fs.existsSync(store) || incomplete().length === 0);
const resumed = submit({resume: true});
assert.equal(resumed.done, false, JSON.stringify(resumed));
const filed = incomplete();
assert.equal(filed.length, 1, JSON.stringify(filed));
assert.ok(filed[0].notRun.some(l => l.includes('usage limit')), JSON.stringify(filed[0]));
submit({resume: true});
assert.equal(incomplete().length, 1, JSON.stringify(incomplete()));
";

#[test]
fn an_audit_its_submit_stops_on_the_limit_files_one_incomplete_record() {
    driven(LIMITED);
}

#[test]
fn a_resume_files_the_held_stop_its_submit_died_before_filing() {
    driven(DIED_BEFORE_FILING);
}

/// [`SETUP`] then `script`, through Node, against the freshly built binary and an isolated store.
#[expect(
    clippy::unwrap_used,
    reason = "a fixture failure fails the test it serves"
)]
fn driven(script: &str) {
    let home = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    let out = Command::new("node")
        .args(["--input-type=module", "-e", &format!("{SETUP}{script}")])
        .env("ROOT", root)
        .env("CRAFT_BIN", env!("CARGO_BIN_EXE_craft"))
        .env("HOME", home.path())
        .env("CRAFT_CODE_GRAPH", "")
        .env_remove("CRAFT_RUNS_DIR")
        .env_remove("CRAFT_MEMORY")
        .current_dir(home.path())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
