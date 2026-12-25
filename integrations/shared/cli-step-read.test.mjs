// Direct unit tests for cli-step-read.mjs: shared step parsing, finished fields, and status-step adaptation.
import assert from 'node:assert/strict'
import { test } from 'vitest'

import { finishedFields, pathOf, readStepWith, statusStep } from './cli-step-read.mjs'

const VALID_TASK = {
  id: 'lens-1',
  label: 'lens:correctness',
  model: 'sonnet',
  promptFile: '/tmp/run/p.md',
  schemaFile: '/tmp/run/s.json',
  answerFile: '/tmp/run/a.json',
  plan: { agent: null, model: 'sonnet', deadlineMs: 1000, floorMs: 200, fallback: 'none' },
}

/** @param {Record<string, unknown>} v */
const okFinished = v => ({ step: finishedFields(v) })

test('pathOf keeps safe absolute paths and empties relative or control-character strings', () => {
  assert.equal(pathOf('/tmp/run'), '/tmp/run')
  assert.equal(pathOf('C:\\craft\\run'), 'C:\\craft\\run')
  assert.equal(pathOf('relative/path'), '')
  assert.equal(pathOf('/tmp/\nbad'), '')
  assert.equal(pathOf(42), '')
})

test('finishedFields extracts common fields and normalizes filing and stopFiling', () => {
  const full = finishedFields({
    run: '/tmp/run',
    stopped: { cause: 'limit', text: 'weekly' },
    recordFile: '/tmp/rec.json',
    line: 'stopped line',
    resume: 'craft audit submit --run /tmp/run',
    degraded: ['note-1', 10],
    notes: ['n-1', false],
    filing: { runDir: '/tmp/run', rejoin: true, lost: ['a — b'], record: 'filed' },
    stopFiling: { filed: true, lost: ['x — y', 3], why: 'waiting', pending: '/tmp/p' },
  })
  assert.deepEqual(full, {
    run: '/tmp/run',
    done: true,
    stopped: true,
    recordFile: '/tmp/rec.json',
    line: 'stopped line',
    resume: 'craft audit submit --run /tmp/run',
    degraded: ['note-1'],
    notes: ['n-1'],
    filing: { runDir: '/tmp/run', rejoin: true, lost: ['a — b'], record: 'filed' },
    stopFiling: { filed: true, lost: ['x — y'], why: 'waiting', pending: '/tmp/p' },
  })

  const bare = finishedFields({
    run: '/tmp/run',
    stopped: false,
    recordFile: 'rel.json',
    stopFiling: 'not-object',
  })
  assert.equal(bare.stopped, false)
  assert.equal(bare.recordFile, '')
  assert.equal(bare.filing, null)
  assert.equal(bare.stopFiling, null)
})

test('readStepWith handles command errors, non-JSON, non-objects, missing run, pending steps, and finished steps', () => {
  assert.deepEqual(readStepWith({ limit: 'weekly' }, okFinished), { error: 'stopped: usage limit reached (weekly)' })
  assert.deepEqual(readStepWith({ exitCode: 1, stdout: '', stderr: 'failed' }, okFinished), { error: 'the command exited 1: failed' })
  assert.deepEqual(readStepWith({ exitCode: 0, stdout: 'not-json', stderr: '' }, okFinished), { error: 'the command printed no JSON: not-json' })
  assert.deepEqual(readStepWith({ exitCode: 0, stdout: '[]', stderr: '' }, okFinished), { error: 'the command is no JSON object' })
  assert.deepEqual(readStepWith({ exitCode: 0, stdout: JSON.stringify({ run: 'rel', done: false }), stderr: '' }, okFinished), {
    error: 'the step names no run directory',
  })

  const pending = readStepWith(
    { exitCode: 0, stdout: JSON.stringify({ run: '/tmp/run', done: false, tasks: [VALID_TASK], phase: 'verify', repo: '/work/repo' }), stderr: '' },
    okFinished,
  )
  assert.deepEqual(pending, { step: { run: '/tmp/run', done: false, tasks: [VALID_TASK], phase: 'verify', repo: '/work/repo' } })

  const badPending = readStepWith({ exitCode: 0, stdout: JSON.stringify({ run: '/tmp/run', done: false, tasks: [] }), stderr: '' }, okFinished)
  assert.deepEqual(badPending, { error: 'the step carries no well-formed tasks' })

  const finished = readStepWith({ exitCode: 0, stdout: JSON.stringify({ run: '/tmp/run', done: true, line: 'Approve' }), stderr: '' }, okFinished)
  assert.ok('step' in finished && finished.step.done)
  assert.equal(finished.step.line, 'Approve')
})

test('statusStep synthesizes a stopped finished step only when stopped is an object and done is not true', () => {
  /** @type {Record<string, unknown>[]} */
  const received = []
  /** @param {Record<string, unknown>} v */
  const capture = v => {
    received.push(v)
    return okFinished(v)
  }

  statusStep({ run: '/tmp/run', done: false, stopped: { cause: 'limit', text: 'daily' }, resume: 'keep' }, capture)
  const first = received[0]
  assert.ok(first)
  assert.equal(first['done'], true)
  assert.equal(first['line'], 'stopped: usage limit reached (daily)')
  assert.equal(first['resume'], '')
  assert.equal(first['run'], '/tmp/run')

  statusStep({ stopped: { cause: 'deaths', text: 'all died' } }, capture)
  const second = received[1]
  assert.ok(second)
  assert.equal(second['run'], '')
  assert.equal(second['line'], 'stopped: all died')

  const alreadyDone = { run: '/tmp/run', done: true, stopped: { cause: 'limit', text: 'daily' }, line: 'orig', resume: 'keep' }
  statusStep(alreadyDone, capture)
  assert.equal(received[2], alreadyDone)

  const normal = { run: '/tmp/run', done: false, line: 'plain' }
  statusStep(normal, capture)
  assert.equal(received[3], normal)
})
