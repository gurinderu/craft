// Direct unit tests for cli-step-driver.mjs: end-to-end step-protocol driver paths in-process.
import assert from 'node:assert/strict'
import { test } from 'vitest'

import { runCliSteps } from './cli-step-driver.mjs'
import { finishedFields } from './cli-step-read.mjs'
import { UNKNOWN_COMPLETION } from './cli-review-stop.mjs'

/** @type {import('./cli-step-read.mjs').StepKind<import('./cli-step-read.mjs').KindFinished>} */
const KIND = {
  engine: 'audit',
  kind: 'audit',
  title: 'Audit',
  maxRounds: 2,
  start: (bin, v, rr, r) => `${bin} audit start --v ${v} --rr ${rr} --r ${r}`,
  startTimeout: 'in 60s',
  finished: v => ({ step: finishedFields(v) }),
  answer: s => `## Audit\n\nOK ${s.run}`,
}

const TASK = {
  id: 'lens-1',
  label: 'lens:sec',
  model: 'sonnet',
  promptFile: '/tmp/run/p.md',
  schemaFile: '/tmp/run/s.json',
  answerFile: '/tmp/run/a.json',
  plan: { agent: null, model: 'sonnet', deadlineMs: 1000, floorMs: 100, fallback: /** @type {const} */ ('none') },
}

/** @param {Record<string, unknown>} args @param {Record<string, unknown | ((p: string) => unknown)>} replies */
function makeSandbox(args, replies) {
  /** @type {string[]} */
  const logs = []
  /** @type {string[]} */
  const phases = []
  /** @type {Array<{ label: string, prompt: string }>} */
  const calls = []
  /** @type {import('./cli-review-steps.mjs').Sandbox} */
  const sb = {
    args,
    budget: { spent: () => 120 },
    parallel: thunks => Promise.all(thunks.map(t => t())),
    phase: p => {
      phases.push(p)
    },
    log: m => {
      logs.push(m)
    },
    agent: async (prompt, opts) => {
      const label = String(opts?.['label'] ?? '')
      calls.push({ label, prompt })
      const entry = replies[label]
      return typeof entry === 'function' ? entry(prompt) : entry
    },
  }
  return { logs, phases, calls, sb }
}

/** @param {unknown} v */
const ok = v => ({ exitCode: 0, stdout: typeof v === 'string' ? v : JSON.stringify(v), stderr: '' })

test('runCliSteps runs binary lookup, start, task dispatch, submit, and finished answer', async () => {
  const { sb, logs, phases, calls } = makeSandbox(
    { craftBin: '/opt/craft', repo: '/work/repo' },
    {
      'step:locate': ok(''),
      'step:start': ok({ run: '/tmp/run', done: false, phase: 'Lens', tasks: [TASK], hostLog: ['start note'] }),
      'lens:sec': 'done',
      'step:submit:1': ok({ run: '/tmp/run', done: true, line: 'Approve' }),
    },
  )
  const out = await runCliSteps(sb, '0.40.1', KIND)
  assert.equal(out, '## Audit\n\nOK /tmp/run')
  assert.deepEqual(phases, ['Start', 'Agents', 'Submit'])
  assert.ok(logs.some(l => l.includes('start note')))
  assert.ok(logs.some(l => l.includes('audit 0.40.1: /opt/craft over /work/repo')))
  assert.ok(calls.some(c => c.label === 'lens:sec'))
})

test('runCliSteps stops and notes NO_BINARY when binary resolution fails', async () => {
  const { sb, phases } = makeSandbox({}, { 'step:resolve': { exitCode: 1, stdout: '', stderr: 'no fetcher' } })
  const out = await runCliSteps(sb, '0.40.1', KIND)
  assert.match(out, /^## Audit\n\n⚠️ INCOMPLETE —/)
  assert.ok(out.includes('No run record was filed'))
  assert.deepEqual(phases, ['Start', 'Record'])
})

test('runCliSteps files argument refusal without opening a run', async () => {
  const { sb, phases, calls } = makeSandbox(
    { craftBin: '/opt/craft', craftRoot: '/p/craft' },
    {
      'step:root': ok('root=/p/craft\n'),
      'step:start': { exitCode: 2, stdout: JSON.stringify({ refused: [{ why: 'bad flag', class: 'bad_arg' }] }), stderr: '' },
      'step:unfinished': ok({ filed: true, lost: [] }),
    },
  )
  const out = await runCliSteps(sb, '0.40.1', KIND)
  assert.match(out, /^## Verdict\n⚠️ INCOMPLETE —/)
  assert.deepEqual(phases, ['Start', 'Record'])
  assert.ok(calls.some(c => c.label === 'step:unfinished'))
})

test('runCliSteps handles start lost, busy opening, resume recovery (unknown and unrecorded), and maxRounds give-up', async () => {
  const lostStart = makeSandbox(
    { craftBin: '/opt/craft', craftRoot: '/p/craft' },
    {
      'step:root': ok('root=/p/craft\n'),
      'step:start': { exitCode: 1, stdout: '', stderr: 'boom' },
      'step:unfinished': ok({ filed: true, lost: [] }),
    },
  )
  const outLost = await runCliSteps(lostStart.sb, '0.40.1', KIND)
  assert.match(outLost, /^## Audit\n\n⚠️ INCOMPLETE — audit stopped:/)
  assert.deepEqual(lostStart.phases, ['Start', 'Record'])
  assert.ok(lostStart.calls.some(c => c.label === 'step:unfinished'))

  const busyOpen = makeSandbox(
    { craftBin: '/opt/craft', craftRoot: '/p/craft', run: '/tmp/run' },
    {
      'step:root': ok('root=/p/craft\n'),
      'step:resume': { exitCode: 75, stdout: JSON.stringify({ busy: { run: '/tmp/run', why: 'pid 11' } }), stderr: '' },
    },
  )
  const outBusy = await runCliSteps(busyOpen.sb, '0.40.1', KIND)
  assert.ok(outBusy.includes('pid 11'))
  assert.deepEqual(busyOpen.phases, ['Start'])
  assert.ok(!busyOpen.calls.some(c => c.label === 'step:unfinished'))

  const resumeUnknown = makeSandbox(
    { craftBin: '/opt/craft', craftRoot: '/p/craft', run: '/tmp/run' },
    {
      'step:root': ok('root=/p/craft\n'),
      'step:resume': null,
      'step:recover': ok({ ending: 'unknown', failure: 'no state' }),
    },
  )
  const outUnknown = await runCliSteps(resumeUnknown.sb, '0.40.1', KIND)
  assert.ok(outUnknown.includes(UNKNOWN_COMPLETION))
  assert.ok(outUnknown.includes('no state'))
  assert.deepEqual(resumeUnknown.phases, ['Start'])

  const resumeUnrecorded = makeSandbox(
    { craftBin: '/opt/craft', craftRoot: '/p/craft', run: '/tmp/run' },
    {
      'step:root': ok('root=/p/craft\n'),
      'step:resume': null,
      'step:recover': ok({ ending: 'unrecorded', why: 'refile failed' }),
    },
  )
  const outUnrec = await runCliSteps(resumeUnrecorded.sb, '0.40.1', KIND)
  assert.ok(outUnrec.includes('refile failed'))
  assert.deepEqual(resumeUnrecorded.phases, ['Start'])
  assert.ok(!resumeUnrecorded.calls.some(c => c.label === 'step:unfinished'))

  const gaveUp = makeSandbox(
    { craftBin: '/opt/craft', craftRoot: '/p/craft' },
    {
      'step:root': ok('root=/p/craft\n'),
      'step:start': ok({ run: '/tmp/run', done: false, tasks: [TASK] }),
      'lens:sec': 'done',
      'step:submit:1': ok({ run: '/tmp/run', done: false, tasks: [TASK] }),
      'step:submit:2': ok({ run: '/tmp/run', done: false, tasks: [TASK] }),
      'step:unfinished': ok({ filed: true, lost: [] }),
    },
  )
  const outGaveUp = await runCliSteps(gaveUp.sb, '0.40.1', KIND)
  assert.ok(outGaveUp.includes('gave up after 2 rounds'))
  assert.deepEqual(gaveUp.phases, ['Start', 'Agents', 'Submit', 'Agents', 'Submit', 'Record'])
  assert.ok(gaveUp.calls.some(c => c.label === 'step:unfinished'))
})
