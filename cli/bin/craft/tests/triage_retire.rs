//! The JavaScript driver over the freshly built CLI when the lean task agent is not registered
//! (realm @nick/craft, nodes #152, #841): its first task throws the session's missing-type wording
//! and falls back to the default agent; the binary, told so by the submit's observations, retires
//! the type, plans the next task straight onto the default agent, and hands the driver the lines to
//! log. Node and Bash are CI prerequisites.

use std::path::Path;
use std::process::Command;

const RETIRE: &str = r"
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
const MISSING = 'Agent type ' + JSON.stringify('craft:review-task').replaceAll('\x22', '\x27') + ' not found. Available agents: general-purpose';
const calls = [];
const logs = [];
const text = await runCliTriage({
  args: {report, repo: home, craftBin: process.env.CRAFT_BIN, craftRoot: path.join(process.env.ROOT, 'integrations/claude-code')},
  phase() {}, log: l => logs.push(l), parallel: jobs => Promise.all(jobs.map(f => f())),
  agent: async (prompt, opts) => {
    if (opts.label.startsWith('step:')) {
      const out = execute(commandOf(prompt));
      return {exitCode: out.status, stdout: out.stdout, stderr: out.stderr};
    }
    calls.push([opts.label, opts.agentType ?? 'default']);
    if (opts.agentType === 'craft:review-task') throw new Error(MISSING);
    const file = /to (\/\S+\.json) \(create/.exec(prompt)?.[1];
    assert.ok(file, prompt);
    const answer = /plan/.test(opts.label) ? {plan_markdown: 'BODY', summary: 'SUM', ledger: []} : {source: 'review', findings: []};
    fs.writeFileSync(file, JSON.stringify(answer));
    return 'done';
  },
}, '9.9.9');
assert.ok(text.includes('The plan is '), text);
const [gather, ...rest] = calls;
assert.deepEqual([gather, calls[1]], [[gather[0], 'craft:review-task'], [gather[0], 'default']], JSON.stringify(calls));
assert.ok(rest.length >= 2, JSON.stringify(calls));
assert.ok(rest.slice(1).every(([, on]) => on === 'default'), 'retired: every later task straight to the default agent ' + JSON.stringify(calls));
assert.ok(logs.some(l => l.includes('craft:review-task could not launch: it and every later task of this run go to the default agent type')), logs.join('\n'));
assert.ok(logs.some(l => l.startsWith('round 1: 1 task(s) on `craft:review-task` ran on the default agent type instead (the first failed with \x22Error: Agent type')), logs.join('\n'));
assert.ok(!text.includes('DEGRADED'), 'the lean agent costs more, it is no weaker: ' + text);
const runs = path.join(home, '.craft', 'runs', 'cli');
const [dir] = fs.readdirSync(runs);
const memo = JSON.parse(fs.readFileSync(path.join(runs, dir, 'host-plan.json'), 'utf8'));
assert.deepEqual(memo.retired, ['craft:review-task']);
";

#[test]
fn a_missing_lean_agent_is_retired_and_the_next_task_planned_onto_the_default() {
    let home = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap();
    let out = Command::new("node")
        .args(["--input-type=module", "-e", RETIRE])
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
