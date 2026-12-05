// The `audit` tool on a stand-in for the craft binary (named by CRAFT_BIN): its arguments become `craft audit run`'s
// flags, `path` one flag per word, each delegated task a child session of the caller, and the exit and the answer are
// the binary's — an audit that left files unread is never titled by its verdict.
import { afterEach, test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { writeExecutable } from '../../shared/write-executable.mjs'
import { AUDIT_ARGS as SHARED } from '../../shared/craft-run-flags.mjs'
import { AUDIT_ARGS } from './audit.ts'
import { TOOLS } from './tools.ts'

const saved = process.env['CRAFT_BIN']
afterEach(() => {
  if (saved === undefined) delete process.env['CRAFT_BIN']
  else process.env['CRAFT_BIN'] = saved
})

/** @returns {import('./host.ts').Host & { asked: import('./host.ts').ChildRequest[] }} */
function fakeHost() {
  /** @type {import('./host.ts').ChildRequest[]} */
  const asked = []
  return {
    asked,
    directory: os.tmpdir(),
    worktree: os.tmpdir(),
    sh: () => Promise.resolve(''),
    callerModel: () => Promise.resolve(undefined),
    agents: () => Promise.resolve(['review-task', 'rust-reviewer']),
    runChild: req => {
      asked.push(req)
      return Promise.resolve('judged')
    },
  }
}

const ROUND = { type: 'round', round: 1, phase: 'lenses', tasks: 1 }
const TASK = { type: 'task', key: 2, id: 'l1', label: 'lens a #1', agent: 'rust-reviewer', model: 'q/n', cwd: '/repo', prompt: 'read batch 1' }
const DONE = { type: 'audit_result', verdict: 'Block', report: '/r/report.md', unread: null, unjudged: null, run: '/r', stopped: null, exit_code: 0 }

/**
 * A stand-in binary like the triage's: argv kept, its round said, one task handed out, its reply kept, then `last` and
 * `answer` (kept in a file, its quotes as the binary prints them).
 * @param {Record<string, unknown>} [last]
 */
function binary(last = DONE, answer = 'The audit is complete. Its verdict: Block.', code = 0) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-audit-'))
  const bin = path.join(dir, 'craft')
  fs.writeFileSync(path.join(dir, 'answer'), answer)
  writeExecutable(
    bin,
    `#!/bin/sh\nfor a in "$@"; do printf '%s\\n' "$a"; done > "${dir}/argv"\necho '${JSON.stringify(ROUND)}' >&2\necho '${JSON.stringify(TASK)}' >&2\nread -r line\nprintf '%s\\n' "$line" > "${dir}/reply"\necho '${JSON.stringify(last)}' >&2\ncat "${dir}/answer"\nexit ${code}\n`,
  )
  process.env['CRAFT_BIN'] = bin
  return dir
}

const argvOf = (/** @type {string} */ dir) => fs.readFileSync(path.join(dir, 'argv'), 'utf8').trimEnd().split('\n')

const audit = (tools = TOOLS) => {
  const spec = tools.find(t => t.name === 'audit')
  assert.ok(spec)
  return spec
}

test('memory flags reach the binary, including an explicit no-recall and a quoted prior file', async () => {
  const dir = binary()
  await audit().run(fakeHost(), { 'prior-decisions': "/it's priors.json", recall: 'false', 'recall-degraded': 'store down' }, {})
  assert.deepEqual(argvOf(dir).slice(7), [
    '--prior-decisions',
    "/it's priors.json",
    '--no-recall',
    '--recall-degraded=store down',
    '--agents',
    'review-task,rust-reviewer',
  ])
  const refused = binary()
  const answer = await audit().run(fakeHost(), { recall: 'off' }, {})
  assert.ok(typeof answer === 'object')
  assert.match(answer.output, /recall="off" refused/)
  assert.ok(!fs.existsSync(path.join(refused, 'argv')))
})

test("the audit's arguments are the binary's flags, each path its own --path, a quoted one kept whole", async () => {
  const dir = binary()
  await audit().run(fakeHost(), { path: 'src "a b"', 'batch-bytes': '9000', 'lens-agents': '6', models: 'x/y' }, { sessionID: 'ses_caller' })
  assert.deepEqual(argvOf(dir), [
    ...['audit', 'run', '--backend', 'opencode', '--events', 'json', '--delegate'],
    ...['--path', 'src', '--path', 'a b', '--batch-bytes', '9000', '--lens-agents', '6', '--models', 'x/y'],
    ...['--agents', 'review-task,rust-reviewer'],
  ])
})

test('on both lines each task runs as a child of the caller on the agent and model the binary named; the verdict titles a finished audit', async () => {
  for (const tools of [TOOLS]) {
    const dir = binary()
    const host = fakeHost()
    /** @type {string[]} */
    const titles = []
    const answer = await audit(tools).run(host, {}, { sessionID: 'ses_caller', progress: t => titles.push(t) })
    const [child] = host.asked
    assert.ok(child)
    assert.equal(child.parentID, 'ses_caller')
    assert.equal(child.title, 'craft audit: lens a #1')
    assert.equal(child.agent, 'rust-reviewer')
    assert.deepEqual(child.model, { providerID: 'q', modelID: 'n' })
    assert.equal(fs.readFileSync(path.join(dir, 'reply'), 'utf8').trim(), JSON.stringify({ key: 2, text: 'judged' }))
    assert.deepEqual(answer, { title: 'craft audit: Block', output: 'The audit is complete. Its verdict: Block.' })
    assert.deepEqual(titles, ['craft audit: lenses, round 1 — 0 running, 0 done'], "the audit's own progress title")
  }
})

test('an audit that left files unread keeps its verdict out of the title and is headed INCOMPLETE with how to go on', async () => {
  const left = { ...DONE, verdict: 'Warning', unread: { count: 4, file: '/r/unread.txt' }, exit_code: 1 }
  binary(left, "The audit is INCOMPLETE. Its verdict: Warning.\n\nTo read what it left: `craft audit run --backend opencode --run '/r'`.", 1)
  const answer = await audit().run(fakeHost(), {}, {})
  assert.ok(typeof answer === 'object')
  assert.equal(answer.title, 'craft audit: INCOMPLETE')
  assert.match(answer.output, /^⚠️ INCOMPLETE — `craft audit run` exited 1: this audit did not finish\.\n\nThe audit is INCOMPLETE\./)
  assert.match(answer.output, /To read what it left: the `audit` tool again with `run` set to `\/r` alone\.$/)
})

test('an audit whose run another process held is titled busy and told to try again, never finished', async () => {
  const held = 'audit could not resume: another process holds the run in /r; nothing was taken, filed or marked — try again once that process lets the run go.'
  binary({ ...DONE, verdict: null, report: null, exit_code: 75 }, held, 75)
  const answer = await audit().run(fakeHost(), { run: '/r' }, {})
  assert.ok(typeof answer === 'object')
  assert.equal(answer.title, 'craft audit: busy')
  assert.ok(
    answer.output.startsWith(
      "⚠️ BUSY — another process holds this audit's run: `craft audit run` exited 75 because its step could not take the run; try again",
    ),
    answer.output,
  )
})

test('a stopped audit is titled stopped, and a resume passes only its run directory', async () => {
  const dir = binary({ ...DONE, verdict: null, report: null, stopped: { kind: 'usage_limit' }, exit_code: 1 }, 'Audit stopped: the usage limit.', 1)
  const answer = await audit().run(fakeHost(), { run: '/r' }, {})
  assert.ok(typeof answer === 'object')
  assert.equal(answer.title, 'craft audit: stopped')
  assert.deepEqual(argvOf(dir).slice(7), ['--run', '/r', '--agents', 'review-task,rust-reviewer'])
})

test('dimensions "false" is the binary\'s --no-dimensions, "true" or none passes nothing, anything else is refused before the binary', async () => {
  for (const [given, tail] of /** @type {[string | undefined, string[]][]} */ ([
    ['false', ['--no-dimensions']],
    ['true', []],
    [undefined, []],
  ])) {
    const dir = binary()
    await audit().run(fakeHost(), given === undefined ? {} : { dimensions: given }, { sessionID: 'ses_caller' })
    assert.deepEqual(argvOf(dir), [
      ...['audit', 'run', '--backend', 'opencode', '--events', 'json', '--delegate'],
      ...tail,
      ...['--agents', 'review-task,rust-reviewer'],
    ])
  }
  const dir = binary()
  const answer = await audit().run(fakeHost(), { dimensions: 'off' }, { sessionID: 'ses_caller' })
  assert.deepEqual(answer, { title: 'craft audit: INCOMPLETE', output: 'dimensions="off" refused: not "true" or "false". Nothing ran.' })
  assert.ok(!fs.existsSync(path.join(dir, 'argv')), 'the binary never ran')
})

test('the tool declares exactly the arguments the shared reader maps to flags (craft-run-flags.mjs)', () => {
  assert.deepEqual([...AUDIT_ARGS], [...SHARED])
})
