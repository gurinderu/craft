// The audit engine (integrations/claude-code/src/audit.js, integrations/shared/cli-audit-steps.mjs) driven end to end with
// scripted agents (integrations/shared/audit-engine-script.mjs): the start with the engine's arguments and the plugin
// root its prompts name, the lens and verifier tasks told where their files are, and the answer — the verdict, where the
// report is, never the report copied, and the counts of what the pass left; a pass that left files unread or findings
// unjudged never reads as clean (realm @nick/craft, node #588). Resumes and lost steps: cli-audit-resume.test.mjs;
// refusals: cli-audit-refusal.test.mjs.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { engineArgsOf, runEngine, withPlan } from './engine-harness.mjs'
import { command, done, issued, lens, LENS_LABEL, logged, pending, ran, RESOLVED, verify, VERSION, writes } from './audit-engine-script.mjs'

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-audit-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

test('the start runs in one foreground Bash call of 600000 ms, the most the Bash tool takes, its gate given a budget inside it', async () => {
  const run = await runEngine('audit', { args: {}, script: { 'step:resolve': RESOLVED, 'step:start': done(RUN) } })
  const prompt = run.calls.find(c => c.label === 'step:start')?.prompt ?? ''
  const timeout = /in one Bash call with a timeout of (\d+) ms \(/.exec(prompt)
  assert.ok(timeout, prompt)
  assert.equal(Number(timeout[1]), 600000)
  const budget = /--gate-budget '(\d+)'/.exec(issued(run, 'step:start'))
  assert.ok(budget, issued(run, 'step:start'))
  const seconds = Number(budget[1])
  assert.ok(seconds * 1000 < 600000, 'the gate leaves the call time to list the files and print its step')
  assert.ok(prompt.includes(`up to ${seconds} s`), prompt)
})

test('a run gets the binary, starts with the engine’s arguments, runs the lens then verifier tasks and names the report', async () => {
  const args = { path: ['src', 'lib dir'], batchBytes: 5000, lensAgents: '3', repo: '/work/repo' }
  const run = await runEngine('audit', {
    args,
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending(RUN, [lens(RUN)]),
      [LENS_LABEL]: writes({ findings: [] }),
      'step:submit:1': pending(RUN, [verify(RUN)], 'verify'),
      'verify 1 rust finding(s)': writes({ verdicts: [] }),
      'step:submit:2': done(RUN, { unverifiedLow: { count: 2, file: `${RUN}/unverified.md` } }),
    },
  })
  assert.equal(issued(run, 'step:start'), `/b/craft audit start --gate-budget '540' --craft-root '/p/craft' --record '${VERSION}' --record-root '/p/craft'`)
  assert.deepEqual(engineArgsOf(run, 'step:start'), args, 'the arguments whole, for the binary to judge and take')
  // Each submit names the plugin root, so the binary binds a resumed step's rubrics against this installation.
  assert.equal(command(run, 'step:submit:1'), `/b/craft audit submit --run '${RUN}' --craft-root '/p/craft'`)
  assert.equal(command(run, 'step:submit:2'), `/b/craft audit submit --run '${RUN}' --craft-root '/p/craft'`)
  assert.equal(run.calls.find(c => c.label === LENS_LABEL)?.opts.model, 'sonnet', 'the lens task runs on the model the binary named')
  assert.equal(run.calls.find(c => c.label.startsWith('verify'))?.opts.model, 'opus', 'the verifier runs on the model the binary named')
  assert.match(run.report, new RegExp(`^## Audit\\n\\nVerdict: Warning\\n\\nThe report is ${RUN}/report\\.md — read that file for the findings`))
  assert.ok(run.report.includes('Counts: unread=0 file(s), unjudged=0 finding(s), unverifiedLow=2 finding(s).'), run.report)
  assert.ok(run.report.includes(`The unverified Low and Info findings are listed in ${RUN}/unverified.md.`), run.report)
  assert.ok(run.report.includes('craft:addressing-findings'), run.report)
  assert.doesNotMatch(run.report, /INCOMPLETE|run=/, 'a clean pass offers no resume')
  assert.deepEqual(logged(run), [], 'the binary files a finished pass’s record itself')
})

for (const [name, args, script, tail] of /** @type {[string, Record<string, unknown>, Record<string, unknown>, string][]} */ ([
  ['nothing given, the released binary', {}, {}, ` --gate-budget '540' --craft-root '/p/craft' --record '${VERSION}' --record-root '/p/craft'`],
  [
    'a local build with its plugin root, checked',
    { craftBin: '/b/craft', craftRoot: '/r/craft' },
    { 'step:root': ran('root=/r/craft\n') },
    ` --gate-budget '540' --craft-root '/r/craft' --record '${VERSION}' --record-root '/r/craft'`,
  ],
  [
    'a local build alone: its prompts name the root above it, the record the one located',
    { craftBin: '/b/craft' },
    { 'step:locate': ran('root=/l/craft\n') },
    ` --gate-budget '540' --record '${VERSION}' --record-root '/l/craft'`,
  ],
]))
  test(`the start names the plugin root its prompts read the skills under — ${name}`, async () => {
    const run = await runEngine('audit', { args, script: { 'step:resolve': RESOLVED, ...script, 'step:start': done(RUN, { verdict: 'Approve' }) } })
    assert.equal(issued(run, 'step:start'), `/b/craft audit start${tail}`)
    assert.match(run.report, /^## Audit\n\nVerdict: Approve\n\n/)
  })

test('a pass the binary ended INCOMPLETE says so first, names the unread file and how to go on, and is filed by no one here', async () => {
  const more = { verdict: 'Block (INCOMPLETE)', unread: { count: 3, file: `${RUN}/unread.txt` }, unjudged: 1, resume: 'r' }
  const run = await runEngine('audit', { args: {}, script: { 'step:resolve': RESOLVED, 'step:start': done(RUN, more) } })
  assert.match(run.report, /^## Audit\n\n⚠️ INCOMPLETE — verdict Block \(INCOMPLETE\): /)
  assert.ok(run.report.includes('Counts: unread=3 file(s), unjudged=1 finding(s), unverifiedLow=0 finding(s).'), run.report)
  assert.ok(run.report.includes(`The unread files are listed in ${RUN}/unread.txt.`), run.report)
  assert.ok(run.report.includes(`craft:audit run=${RUN}`), run.report)
  assert.deepEqual(logged(run), [])
})

for (const [name, more] of Object.entries({
  'an unread file': { verdict: 'Approve', unread: { count: 1, file: '/r/unread.txt' } },
  'an unjudged finding': { verdict: 'Approve', unjudged: 2 },
  'a verdict of INCOMPLETE alone': { verdict: 'INCOMPLETE' },
}))
  test(`a pass with ${name} never reads as clean`, async () => {
    const run = await runEngine('audit', { args: {}, script: { 'step:resolve': RESOLVED, 'step:start': done(RUN, more) } })
    assert.ok(run.report.startsWith(`## Audit\n\n⚠️ INCOMPLETE — verdict ${more.verdict}: `), run.report)
    assert.ok(run.report.includes(`craft:audit run=${RUN}`), run.report)
  })

test('a record the binary could not land is said, with how to file it again', async () => {
  const filing = { pass: 1, record: 'failed', file: '', lost: ['the run record — the index lock stayed taken'] }
  const run = await runEngine('audit', { args: {}, script: { 'step:resolve': RESOLVED, 'step:start': done(RUN, { verdict: 'Approve', resume: 'r', filing }) } })
  assert.match(run.report, /^## Audit\n\nVerdict: Approve\n\n/)
  assert.match(run.report, /Telemetry lost[\s\S]*the run record — the index lock stayed taken/)
  assert.ok(run.report.includes(`craft:audit run=${RUN}`), run.report)
})

test('the gate’s line follows the verdict: a red gate’s Block, run with no lens, says why', async () => {
  const line = '⛔ Block — mechanical gate is red (nix). Fix the gate before a semantic review is worthwhile.'
  const run = await runEngine('audit', { args: {}, script: { 'step:resolve': RESOLVED, 'step:start': done(RUN, { verdict: 'Block', line }) } })
  assert.ok(run.report.startsWith(`## Audit\n\nVerdict: Block\n\n${line}\n\nThe report is `), run.report)
  assert.doesNotMatch(run.report, /INCOMPLETE/)
})

test("gate=false and dimensions=false reach the binary in the engine's arguments; the start keeps the gate's budget for a gate it may run", async () => {
  const run = await runEngine('audit', {
    args: { gate: false, dimensions: false },
    script: { 'step:resolve': RESOLVED, 'step:start': done(RUN, { verdict: 'Approve' }) },
  })
  assert.equal(issued(run, 'step:start'), `/b/craft audit start --gate-budget '540' --craft-root '/p/craft' --record '${VERSION}' --record-root '/p/craft'`)
  assert.deepEqual(engineArgsOf(run, 'step:start'), { gate: false, dimensions: false })
})

/** A dimension task as the binary prints it. @param {string} name @param {string} model @param {string} [agentType] */
const dimension = (name, model, agentType) =>
  withPlan({
    id: `dimension-1-${name}`,
    label: `dimension ${name} · whole scope`,
    model,
    kind: 'dimension',
    ...(agentType ? { agentType } : {}),
    promptFile: `${RUN}/tasks/dimension-1-${name}.md`,
    schemaFile: `${RUN}/tasks/dimension-1-${name}.schema.json`,
    answerFile: `${RUN}/answers/dimension-1-${name}.json`,
  })

/** What a submit tells the binary it saw of the round's tasks (`--observed`), parsed; null when it says nothing. @param {string} cmd */
const observedOf = cmd => {
  const quoted = / --observed '((?:[^']|'\\'')*)'/.exec(cmd)?.[1]
  return quoted === undefined ? null : JSON.parse(quoted.replaceAll(`'\\''`, `'`))
}

test('a dimension runs on the model and the agent the binary named, the Rust ones on craft’s own agents', async () => {
  const answer = { lens: 'd', findings: [], evidence: 'Evidence: read' }
  const run = await runEngine('audit', {
    args: {},
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending(RUN, [
        dimension('architecture', 'opus'),
        dimension('rust-security', 'opus', 'rust-security-scanner'),
        dimension('rust-miri', 'opus', 'rust-miri'),
        dimension('rust-crate-decomposition', 'opus', 'rust-architecture-reviewer'),
      ]),
      'dimension architecture · whole scope': writes(answer),
      'dimension rust-security · whole scope': writes(answer),
      'dimension rust-miri · whole scope': writes(answer),
      'dimension rust-crate-decomposition · whole scope': writes(answer),
      'step:submit:1': done(RUN, { verdict: 'Approve' }),
    },
  })
  const typeOf = (/** @type {string} */ name) => run.calls.find(c => c.label === `dimension ${name} · whole scope`)?.opts.agentType
  assert.equal(typeOf('architecture'), 'craft:review-task', 'a language-independent dimension on the lean task agent')
  assert.equal(typeOf('rust-security'), 'craft:rust-security-scanner')
  assert.equal(typeOf('rust-miri'), 'craft:rust-miri')
  assert.equal(typeOf('rust-crate-decomposition'), 'craft:rust-architecture-reviewer')
  assert.equal(run.calls.find(c => c.label.startsWith('dimension architecture'))?.opts.model, 'opus')
  assert.doesNotMatch(command(run, 'step:submit:1'), /--observed/, 'every agent was there')
})

test('a Rust dimension whose agent this session lacks runs on the bare prompt, said as such to the binary', async () => {
  const answer = { lens: 'd', findings: [], evidence: 'Evidence: read' }
  const run = await runEngine('audit', {
    args: {},
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending(RUN, [dimension('rust-security', 'opus', 'rust-security-scanner')]),
      'dimension rust-security · whole scope': (/** @type {{ prompt: string, opts: { agentType?: string } }} */ c) => {
        if (c.opts.agentType === 'craft:rust-security-scanner')
          throw new Error("Agent type 'craft:rust-security-scanner' not found. Available agents: general-purpose")
        return writes(answer)(c)
      },
      'step:submit:1': done(RUN, { verdict: 'Approve' }),
    },
  })
  const seen = observedOf(command(run, 'step:submit:1'))
  assert.deepEqual(
    seen?.tasks.map((/** @type {{ on: string, agent?: string, got?: string }} */ t) => [t.on, t.agent, t.got]),
    [
      ['named', 'craft:rust-security-scanner', 'threw'],
      ['default', 'craft:rust-security-scanner', 'answered'],
    ],
    JSON.stringify(seen),
  )
})

test('the dimensions the binary names NOT RUN are said in the answer of a pass they leave INCOMPLETE', async () => {
  const more = {
    verdict: 'Warning (INCOMPLETE)',
    resume: 'r',
    dimensionsNotRun: ['rust-security: NOT RUN (it said it could not run: cargo-audit not installed)'],
  }
  const run = await runEngine('audit', { args: {}, script: { 'step:resolve': RESOLVED, 'step:start': done(RUN, more) } })
  assert.match(run.report, /^## Audit\n\n⚠️ INCOMPLETE — verdict Warning \(INCOMPLETE\): /)
  assert.ok(run.report.includes('Dimensions NOT RUN: rust-security: NOT RUN (it said it could not run: cargo-audit not installed).'), run.report)
  assert.ok(run.report.includes(`craft:audit run=${RUN}`), run.report)
})
