// The `triage-findings` tool on a stand-in for the craft binary (named by CRAFT_BIN): its arguments become
// `craft triage run`'s flags, each delegated task a child session of the caller, and the exit and the answer are the
// binary's — a stopped or unfinished triage is never titled as a plan.
import { afterAll, afterEach, test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { writeExecutable } from '../../shared/write-executable.mjs'
import { TRIAGE_ARGS as SHARED } from '../../shared/craft-run-flags.mjs'
import { TRIAGE_ARGS } from './triage-findings.ts'
import { TOOLS } from './tools.ts'
import { stringArgs } from './host.ts'

const saved = { bin: process.env['CRAFT_BIN'], models: process.env['CRAFT_OPENCODE_MODELS'] }
// The caller's model reaches the flags only while the environment names none.
delete process.env['CRAFT_OPENCODE_MODELS']
afterEach(() => {
  if (saved.bin === undefined) delete process.env['CRAFT_BIN']
  else process.env['CRAFT_BIN'] = saved.bin
})
afterAll(() => {
  if (saved.models !== undefined) process.env['CRAFT_OPENCODE_MODELS'] = saved.models
})

/** @param {string[]} [agents] @returns {import('./host.ts').Host & { asked: import('./host.ts').ChildRequest[] }} */
function fakeHost(agents = ['review-task']) {
  /** @type {import('./host.ts').ChildRequest[]} */
  const asked = []
  return {
    asked,
    directory: os.tmpdir(),
    worktree: os.tmpdir(),
    sh: () => Promise.resolve(''),
    callerModel: () => Promise.resolve({ providerID: 'p', modelID: 'm' }),
    agents: () => Promise.resolve(agents),
    runChild: req => {
      asked.push(req)
      return Promise.resolve('validated')
    },
  }
}

const PHASE = { type: 'phase', name: 'validate' }
const TASK = { type: 'task', key: 1, id: 'v1', label: 'validate f1', agent: 'review-task', model: null, cwd: '/wt', prompt: 'judge f1' }
const PLAN = { type: 'triage_result', plan_file: '/r/plan.json', summary: '1 accepted', run: '/r', stopped: null, exit_code: 0 }

/**
 * A stand-in binary that keeps its argv, says its phase, hands out one task, keeps the reply it reads, then ends with
 * `last` and `answer` (kept in a file, its quotes as the binary prints them) and exits `code`.
 * @param {Record<string, unknown>} [last] @returns {string} the directory it keeps them in
 */
function binary(last = PLAN, answer = 'The plan is /r/plan.json.', code = 0) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-triage-'))
  const bin = path.join(dir, 'craft')
  fs.writeFileSync(path.join(dir, 'answer'), answer)
  writeExecutable(
    bin,
    `#!/bin/sh\necho "$*" > "${dir}/argv"\necho '${JSON.stringify(PHASE)}' >&2\necho '${JSON.stringify(TASK)}' >&2\nread -r line\nprintf '%s\\n' "$line" > "${dir}/reply"\necho '${JSON.stringify(last)}' >&2\ncat "${dir}/answer"\nexit ${code}\n`,
  )
  process.env['CRAFT_BIN'] = bin
  return dir
}

const triage = (tools = TOOLS) => {
  const spec = tools.find(t => t.name === 'triage-findings')
  assert.ok(spec)
  return spec
}

test("the triage's arguments are the binary's flags by name, blank ones left out, the caller's model and agents added", async () => {
  const dir = binary()
  const args = { report: '/f.md', pr: '42', base: 'abc', 'pr-base': 'def', repo: ' ', 'prior-decisions': '/d.json', concurrency: '2' }
  await triage().run(fakeHost(), args, { sessionID: 'ses_caller' })
  assert.equal(
    fs.readFileSync(path.join(dir, 'argv'), 'utf8').trim(),
    'triage run --backend opencode --events json --delegate --report /f.md --pr 42 --base abc --pr-base def --prior-decisions /d.json --concurrency 2 --models p/m --agents review-task',
  )
})

test("the session's own recall reaches the binary: `recall` false its --no-recall, `recall-degraded` its one-word why", async () => {
  const dir = binary()
  const args = { report: '/f.md', 'prior-decisions': "/it's priors.json", recall: 'false', 'recall-degraded': 'store down' }
  await triage().run(fakeHost(), args, { sessionID: 'ses_caller' })
  assert.equal(
    fs.readFileSync(path.join(dir, 'argv'), 'utf8').trim(),
    "triage run --backend opencode --events json --delegate --report /f.md --prior-decisions /it's priors.json --no-recall --recall-degraded=store down --models p/m --agents review-task",
  )
})

test('the registered tool declares the recall arguments, and a call through its declared arguments reaches the binary with them', async () => {
  const spec = triage()
  for (const name of ['recall', 'recall-degraded']) assert.deepEqual(spec.args[name], { optional: true }, name)
  const dir = binary()
  const input = { report: '/f.md', 'prior-decisions': '/d.json', recall: 'false', 'recall-degraded': 'store down' }
  await spec.run(fakeHost(), stringArgs(spec, input), { sessionID: 'ses_caller' })
  assert.equal(
    fs.readFileSync(path.join(dir, 'argv'), 'utf8').trim(),
    'triage run --backend opencode --events json --delegate --report /f.md --prior-decisions /d.json --no-recall --recall-degraded=store down --models p/m --agents review-task',
  )
})

test("the triage's description carries the memory rule the memory skill states for OpenCode, in its arguments' names", () => {
  const d = triage().description
  assert.match(
    d,
    /an MCP store the project pins \(`CRAFT_MEMORY` or the `craft-memory:` line\) the run recalls itself, on craft's `memory-recall` agent, which is offered this session's memory-store tools whose names read \(search, look, list, get, read, recall\); a backend that is not MCP \(harness, repo files or none\) it recalls for itself as before: in both cases pass no memory arguments\./,
  )
  assert.match(d, /`recall` "false" beside it only when you already recalled in this session, and `recall-degraded` \(why, in a few words\)/)
  assert.match(d, /the run refuses to start unless given `prior-decisions` or `recall` "false"\./)
  assert.match(d, /An MCP store found by capability and not pinned is out of the run's own agents' reach/)
  assert.match(d, /On a resume \(`run`\) pass no memory arguments\./)
})

test('on both lines each delegated task is a child session of the caller, its reply the binary reads, the plan the answer', async () => {
  for (const tools of [TOOLS]) {
    const dir = binary()
    const host = fakeHost()
    /** @type {string[]} */
    const titles = []
    const answer = await triage(tools).run(host, { report: '/f.md' }, { sessionID: 'ses_caller', progress: t => titles.push(t) })
    const [child] = host.asked
    assert.ok(child)
    assert.equal(child.parentID, 'ses_caller')
    assert.equal(child.title, 'craft triage: validate f1')
    assert.equal(child.agent, 'review-task')
    assert.match(child.prompt, /^WORKING DIRECTORY: this task reviews the repository at the absolute path "\/wt"/)
    assert.equal(fs.readFileSync(path.join(dir, 'reply'), 'utf8').trim(), JSON.stringify({ key: 1, text: 'validated' }))
    assert.deepEqual(answer, { title: 'craft triage: plan ready', output: 'The plan is /r/plan.json.' })
    assert.deepEqual(titles, ['craft triage: validate — 0 running, 0 done'], "the triage's own progress title")
  }
})

test('a stopped triage is titled stopped, headed INCOMPLETE, and keeps the resume hint the binary gave', async () => {
  const stopped = { ...PLAN, plan_file: null, summary: null, stopped: { kind: 'usage_limit', text: 'resets at 5' }, exit_code: 1 }
  binary(stopped, "Triage stopped: resets at 5.\n\nResume: `craft triage run --backend opencode --run '/r/it'\\''s'`.", 1)
  const answer = await triage().run(fakeHost(), { report: '/f.md' }, { sessionID: 'ses_caller' })
  assert.ok(typeof answer === 'object')
  assert.equal(answer.title, 'craft triage: stopped')
  assert.match(answer.output, /^⚠️ INCOMPLETE — `craft triage run` exited 1: this triage did not finish\.\n\nTriage stopped: resets at 5\./)
  assert.match(answer.output, /Resume: the `triage-findings` tool again with `run` set to `\/r\/it's` alone\.$/)
  assert.doesNotMatch(answer.output, /craft triage run --backend/, 'no shell command the tool cannot take')
})

test('a plan the binary did not call complete (exit 1) is titled INCOMPLETE, not plan ready', async () => {
  binary({ ...PLAN, exit_code: 1 }, 'The plan is /r/plan.json.', 1)
  const answer = await triage().run(fakeHost(), { report: '/f.md' }, {})
  assert.ok(typeof answer === 'object')
  assert.equal(answer.title, 'craft triage: INCOMPLETE')
})

test('a resume passes only the run directory; without review-task listed nothing runs', async () => {
  const dir = binary()
  await triage().run(fakeHost(), { run: '/r' }, {})
  assert.equal(fs.readFileSync(path.join(dir, 'argv'), 'utf8').trim(), 'triage run --backend opencode --events json --delegate --run /r --agents review-task')
  fs.rmSync(path.join(dir, 'argv'))
  const refused = await triage().run(fakeHost(['build']), { report: '/f.md' }, {})
  assert.ok(typeof refused === 'object')
  assert.equal(refused.title, 'craft triage: INCOMPLETE')
  assert.match(refused.output, /no `review-task` agent.*Nothing ran\.$/)
  assert.equal(fs.existsSync(path.join(dir, 'argv')), false, 'the binary never ran')
})

test('the tool declares exactly the arguments the shared reader maps to flags (craft-run-flags.mjs)', () => {
  assert.deepEqual([...TRIAGE_ARGS], [...SHARED])
})
