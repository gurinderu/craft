// Direct unit tests for cli-step-rounds.mjs: step rounds, submit handling, busy aside, and lost-step recovery.
import assert from 'node:assert/strict'
import { test } from 'vitest'

import { SUBMIT_TIMEOUT, failureOf, recovered, roundsOf, runCommand } from './cli-step-rounds.mjs'
import { finishedFields } from './cli-step-read.mjs'

/** @type {import('./cli-step-read.mjs').StepKind<import('./cli-step-read.mjs').KindFinished>} */
const KIND = {
  engine: 'audit',
  kind: 'audit',
  title: 'Audit',
  maxRounds: 4,
  start: (bin, v, rr, r) => `${bin} audit start ${v} ${rr} ${r}`,
  startTimeout: 'in 10s',
  finished: v => (typeof v['line'] === 'string' && v['line'] === 'BAD' ? { error: 'bad finished' } : { step: finishedFields(v) }),
  answer: s => `DONE:${s.run}`,
}

const WHERE = { bin: '/opt/craft', root: '/p/craft' }
const NO_LIMIT = { seen: () => '', spent: () => null }
const BUSY_REPLY = { exitCode: 75, stdout: JSON.stringify({ busy: { run: '/tmp/run', why: 'held by pid 99' } }), stderr: '' }

test('runCommand and failureOf format service prompts and harness refusals', async () => {
  /** @type {unknown[]} */
  const args = []
  await runCommand(
    async (...a) => {
      args.push(a)
      return { exitCode: 0, stdout: '{}', stderr: '' }
    },
    'step:x',
    'Submit',
    '/opt/craft audit submit',
    SUBMIT_TIMEOUT,
  )
  assert.equal(args.length, 1)
  const call = /** @type {[string, string, string, string]} */ (args[0])
  assert.equal(call[0], 'step:x')
  assert.equal(call[1], 'Submit')
  assert.ok(call[2].includes('300000 ms'))
  assert.ok(call[2].includes('/opt/craft audit submit'))
  assert.equal(call[3], '/opt/craft audit submit')

  assert.equal(failureOf('audit', { error: 'plain failure' }), 'plain failure')
  assert.match(failureOf('audit', { error: 'ignored', harness: '' }), /a `craft audit` command/)
  assert.match(failureOf('audit', { error: 'ignored', harness: 'craft audit submit' }), /`craft audit submit`/)
})

test('roundsOf wires dispatch, submit (hostLog, busy+aside, normal), heard, gaveUp, and finished', async () => {
  /** @type {string[]} */
  const phases = []
  /** @type {string[]} */
  const logs = []
  /** @type {string[]} */
  const commands = []
  /** @type {unknown[]} */
  const replies = [
    { exitCode: 0, stdout: JSON.stringify({ run: '/tmp/run', done: true, line: 'ok', hostLog: ['from binary'] }), stderr: '' },
    BUSY_REPLY,
    { exitCode: 0, stdout: JSON.stringify({ run: '/tmp/run', aside: ['kept'] }), stderr: '' },
  ]
  /** @type {number[]} */
  const begun = []
  let submittedCount = 0
  /** @type {string[]} */
  const dispatchedTasks = []

  /** @type {import('./cli-review-steps.mjs').Sandbox} */
  const sb = {
    args: {},
    agent: async () => 'done',
    parallel: thunks => Promise.all(thunks.map(t => t())),
    phase: p => {
      phases.push(p)
    },
    log: m => {
      logs.push(m)
    },
  }
  const tasks = {
    begin: (/** @type {number} */ r) => begun.push(r),
    run: async (/** @type {{ id: string }} */ t) => {
      dispatchedTasks.push(t.id)
    },
    observed: async () => '{"round":1,"tasks":[]}',
    submitted: () => {
      submittedCount++
    },
  }
  const serve = async (/** @type {string} */ _l, /** @type {string} */ _t, /** @type {string} */ _p, /** @type {string} */ cmd = '') => {
    commands.push(cmd)
    return replies.shift()
  }

  const rounds = roundsOf(KIND, sb, serve, WHERE, '/tmp/run', { tasks, limit: { seen: () => 'weekly', spent: () => 50 } })
  assert.equal(rounds.maxRounds, 4)

  const pendingStep = {
    run: '/tmp/run',
    done: /** @type {const} */ (false),
    phase: '',
    repo: '/work',
    tasks: [
      {
        id: 't1',
        label: 'lens:a',
        model: 'sonnet',
        promptFile: '/tmp/p',
        schemaFile: '/tmp/s',
        answerFile: '/tmp/a',
        plan: { agent: null, model: 'sonnet', deadlineMs: 1000, floorMs: 100, fallback: /** @type {const} */ ('none') },
      },
    ],
  }
  await rounds.dispatch(pendingStep, 1)
  assert.deepEqual(begun, [1])
  assert.deepEqual(dispatchedTasks, ['t1'])
  assert.equal(phases[0], 'Agents')
  assert.ok(logs[0]?.includes('round 1 (audit):'))

  await rounds.dispatch({ ...pendingStep, phase: 'Verify' }, 2)
  assert.ok(logs[1]?.includes('round 2 (Verify):'))

  const sub1 = await rounds.submit(pendingStep, 1)
  assert.ok('step' in sub1 && sub1.step.done)
  assert.ok(logs.includes('from binary'))
  assert.ok(commands[0]?.includes("--craft-root '/p/craft'"))
  assert.ok(commands[0]?.includes("--limit 'weekly'"))

  const sub2 = await rounds.submit(pendingStep, 2)
  assert.ok('busy' in sub2 && sub2.busy)
  assert.ok(sub2.busy.kept?.includes('set aside'))
  assert.ok(commands[2]?.includes('audit note --aside'))

  rounds.heard(pendingStep)
  assert.equal(submittedCount, 1)

  assert.deepEqual(rounds.gaveUp(pendingStep), {
    stopped: 'audit gave up after 4 rounds; the run is in /tmp/run. To resume it once agents can answer again: the Workflow `craft:audit run=/tmp/run` alone.',
    why: { cause: 'rounds' },
  })
  const fin = finishedFields({ run: '/tmp/run' })
  assert.deepEqual(rounds.finished(fin), { finished: fin })
})

/** @param {unknown} reply */
const serveOnce =
  reply =>
  async (/** @type {string} */ _l, /** @type {string} */ _t, /** @type {string} */ _p, /** @type {string} */ cmd = '', /** @type {string[]} */ cmds = []) => {
    cmds.push(cmd)
    return reply
  }

test('recovered handles busy lost step, busy recovery, finished, and gateCut', async () => {
  const busyLost = await recovered(
    KIND,
    async () => assert.fail('must not call serve'),
    WHERE,
    '/tmp/run',
    {
      error: 'busy',
      busy: { run: '/tmp/run', why: 'pid 1' },
    },
    NO_LIMIT,
  )
  assert.ok('busy' in busyLost)
  assert.ok(busyLost.busy.includes('pid 1'))

  const busyRec = await recovered(KIND, async () => BUSY_REPLY, WHERE, '/tmp/run', { error: 'lost' }, NO_LIMIT)
  assert.ok('busy' in busyRec)
  assert.ok(busyRec.busy.includes('pid 99'))

  /** @type {string[]} */
  const cmds = []
  const finished = await recovered(
    KIND,
    (l, t, p, c) =>
      serveOnce({ exitCode: 0, stdout: JSON.stringify({ ending: 'finished', step: { run: '/tmp/run', done: true, line: 'ok' } }), stderr: '' })(
        l,
        t,
        p,
        c,
        cmds,
      ),
    WHERE,
    '/tmp/run',
    { error: 'lost' },
    { seen: () => '', spent: () => 99 },
  )
  assert.ok('finished' in finished)
  assert.equal(finished.finished.run, '/tmp/run')
  assert.ok(cmds[0]?.includes('--output-tokens 99'))
  assert.ok(cmds[0]?.includes("--craft-root '/p/craft'"))

  const gateCut = await recovered(
    KIND,
    serveOnce({ exitCode: 0, stdout: JSON.stringify({ ending: 'stopped', gateCut: true, filed: { filed: true, lost: [] } }), stderr: '' }),
    WHERE,
    '/tmp/run',
    { error: 'lost' },
    NO_LIMIT,
  )
  assert.ok('stopped' in gateCut)
  assert.ok(gateCut.stopped.includes('while the mechanical gate ran'))
  assert.ok('filed' in gateCut.why)
})

test('recovered handles unrecorded, stopped phases, unknown, failed command, and invalid finished step', async () => {
  const unrecorded = await recovered(
    KIND,
    serveOnce({ exitCode: 0, stdout: JSON.stringify({ ending: 'unrecorded', why: 'refile handed out work' }), stderr: '' }),
    WHERE,
    '/tmp/run',
    { error: 'lost' },
    NO_LIMIT,
  )
  assert.ok('unrecorded' in unrecorded)
  assert.ok(unrecorded.unrecorded.includes('refile handed out work'))

  const unrecordedDefault = await recovered(
    KIND,
    serveOnce({ exitCode: 0, stdout: JSON.stringify({ ending: 'unrecorded' }), stderr: '' }),
    WHERE,
    '/tmp/run',
    { error: 'lost' },
    NO_LIMIT,
  )
  assert.ok('unrecorded' in unrecordedDefault)
  assert.ok(unrecordedDefault.unrecorded.includes('its record was not filed'))

  const stoppedPhase = await recovered(
    KIND,
    serveOnce({ exitCode: 0, stdout: JSON.stringify({ ending: 'stopped', phase: 'lens', filed: { filed: true, lost: [] } }), stderr: '' }),
    WHERE,
    '/tmp/run',
    { error: 'stopped: usage limit reached (daily)' },
    NO_LIMIT,
  )
  assert.ok('stopped' in stoppedPhase)
  assert.ok(stoppedPhase.stopped.startsWith('stopped: usage limit reached (daily) (the binary reports the lens phase).'))
  assert.ok('filed' in stoppedPhase.why)

  const stoppedCurrent = await recovered(
    KIND,
    serveOnce({ exitCode: 0, stdout: JSON.stringify({ ending: 'stopped', phase: '', filed: { filed: true, lost: [] } }), stderr: '' }),
    WHERE,
    '/tmp/run',
    { error: 'lost' },
    NO_LIMIT,
  )
  assert.ok('stopped' in stoppedCurrent)
  assert.ok(stoppedCurrent.stopped.includes('the current phase'))

  const unknownBinary = await recovered(
    KIND,
    serveOnce({ exitCode: 0, stdout: JSON.stringify({ ending: 'unknown', failure: 'corrupt state' }), stderr: '' }),
    WHERE,
    '/tmp/run',
    { error: 'lost' },
    NO_LIMIT,
  )
  assert.ok('unknown' in unknownBinary)
  assert.ok(unknownBinary.unknown.includes('corrupt state'))

  const failedCmd = await recovered(KIND, serveOnce({ exitCode: 1, stdout: '', stderr: 'craft: boom' }), WHERE, '/tmp/run', { error: 'lost' }, NO_LIMIT)
  assert.ok('unknown' in failedCmd)
  assert.ok(failedCmd.unknown.includes('Status recovery failed:'))

  const badFinishedStep = await recovered(
    KIND,
    serveOnce({ exitCode: 0, stdout: JSON.stringify({ ending: 'finished', step: { run: '/tmp/run', done: true, line: 'BAD' } }), stderr: '' }),
    WHERE,
    '/tmp/run',
    { error: 'lost' },
    NO_LIMIT,
  )
  assert.ok('stopped' in badFinishedStep)
  assert.ok('lost' in badFinishedStep.why)
  assert.equal(badFinishedStep.why.lost, 'step')
})
