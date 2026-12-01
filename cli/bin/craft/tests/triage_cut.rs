//! The JavaScript driver cut between a round's tasks and its submit, then resumed, over the freshly
//! built CLI (realm @nick/craft, nodes #752, #762, #841): a task that ran on a substitute agent
//! keeps the driver's observation of it in the run through the real `craft triage note`, the binary
//! keeps the degraded note it gives, and the resumed run's plan leads with DEGRADED though no
//! submit of the cut round ever ran. Node and Bash are CI prerequisites.

use std::path::Path;
use std::process::Command;

const CUT: &str = r"
import assert from 'node:assert/strict';
import fs from 'node:fs';
import path from 'node:path';
import {pathToFileURL} from 'node:url';
import {spawnSync} from 'node:child_process';
const load = name => import(pathToFileURL(path.join(process.env.ROOT, 'integrations/shared', name)));
const {runCliTriage} = await load('cli-triage-steps.mjs');
const home = process.env.HOME;
const report = path.join(home, 'report.md');
fs.writeFileSync(report, 'No findings.');
const execute = command => spawnSync('bash', ['-c', command], {encoding: 'utf8'});
const commandOf = prompt => /```sh\n([\s\S]*?)```/.exec(prompt)?.[1] ?? /\n\n(.+)\n\nReturn \{exitCode/s.exec(prompt)?.[1];
const answerOf = kind => kind === 'gatherReport' ? {source: 'review', findings: []}
  : kind === 'plan' ? {plan_markdown: 'BODY', summary: 'SUM', ledger: []} : null;
const base = {repo: home, craftBin: process.env.CRAFT_BIN, craftRoot: path.join(process.env.ROOT, 'integrations/claude-code')};
let reached = () => {};
const cut = new Promise(r => (reached = r));
const kinds = new Map();
/** The agents of one Workflow: the service steps run for real; `typed` plans every task the start hands out onto a reviewer agent. */
const sandbox = (args, {typed, cutAt}) => ({
  args, phase() {}, log() {}, parallel: jobs => Promise.all(jobs.map(f => f().catch(() => null))),
  agent: async (prompt, opts) => {
    if (opts.label === cutAt) {
      reached(opts.label);
      // The harness cuts the Workflow here: its submit never runs, nothing after it does.
      return new Promise(() => {});
    }
    if (opts.label.startsWith('step:')) {
      const cmd = commandOf(prompt);
      assert.ok(cmd, prompt);
      const out = execute(cmd);
      let stdout = out.stdout;
      if (typed && opts.label === 'step:start') {
        const step = JSON.parse(stdout);
        // As the binary plans a task naming a shipped reviewer agent.
        for (const t of step.tasks) { t.plan = {...t.plan, agent: 'craft:rust-reviewer', fallback: 'default-degraded'}; kinds.set(t.label, t.kind); }
        stdout = JSON.stringify(step);
      }
      return {exitCode: out.status, stdout, stderr: out.stderr};
    }
    if (opts.agentType === 'craft:rust-reviewer') return null;
    const file = /to (\/\S+\.json) \(create/.exec(prompt)?.[1];
    assert.ok(file, prompt);
    const kind = kinds.get(opts.label) ?? (/plan/.test(opts.label) ? 'plan' : 'gatherReport');
    fs.writeFileSync(file, JSON.stringify(answerOf(kind)));
    return 'done';
  },
});
const first = runCliTriage(sandbox({...base, report}, {typed: true, cutAt: 'step:submit:1'}), '9.9.9');
const over = first.then(text => { throw new Error('the cut Workflow ended: ' + text); });
await Promise.race([cut, over]);
const runs = path.join(home, '.craft', 'runs', 'cli');
const [dir] = fs.readdirSync(runs);
const run = path.join(runs, dir);
const kept = JSON.parse(fs.readFileSync(path.join(run, 'host-degraded.json'), 'utf8'));
assert.equal(kept.length, 1, JSON.stringify(kept));
assert.match(kept[0], /^round 1: 1 task\(s\) on `craft:rust-reviewer` ran on the default agent type instead/);
const state = JSON.parse(fs.readFileSync(path.join(run, 'state.json'), 'utf8'));
assert.deepEqual(state.degraded ?? [], [], 'the cut round submitted nothing');
const text = await runCliTriage(sandbox({...base, run}, {typed: false, cutAt: ''}), '9.9.9');
assert.ok(text.includes('DEGRADED'), text);
assert.ok(text.includes(kept[0]), text);
const done = JSON.parse(fs.readFileSync(path.join(run, 'state.json'), 'utf8'));
assert.deepEqual(done.degraded, kept);
assert.ok(!fs.existsSync(path.join(run, 'host-degraded.json')), 'taken by the resume');
assert.ok(!fs.existsSync(path.join(run, 'host-observed.json')), 'the observations it came from too');
";

#[test]
fn a_round_cut_before_its_submit_still_reads_degraded_once_resumed() {
    let home = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    let out = Command::new("node")
        .args(["--input-type=module", "-e", CUT])
        .env("ROOT", root)
        .env("CRAFT_BIN", env!("CARGO_BIN_EXE_craft"))
        .env("HOME", home.path())
        .current_dir(home.path())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}
