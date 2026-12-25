// Direct unit tests for cli-step-record.mjs: refusal reports and unfinished record filing for step drivers.
import assert from 'node:assert/strict'
import { test } from 'vitest'

import { refusalReport, stepRecorder } from './cli-step-record.mjs'
import { NO_BINARY } from './cli-step-unfinished.mjs'

test('refusalReport formats the INCOMPLETE verdict header', () => {
  assert.equal(refusalReport('unknown flag --foo'), '## Verdict\n⚠️ INCOMPLETE — unknown flag --foo')
})

test('stepRecorder records NO_BINARY when binary or serve is absent', async () => {
  /** @type {string[]} */
  const logs = []
  const noBin = stepRecorder(
    { log: m => logs.push(m) },
    'audit',
    '0.40.1',
    async () => ({ exitCode: 0, stdout: '{}', stderr: '' }),
    () => ({
      bin: '',
      run: '/tmp/r',
      repo: '/work',
      root: '/plugin',
    }),
  )
  await noBin.unfinished({ cause: 'rounds' })
  assert.equal(noBin.notes(), NO_BINARY)

  const noServe = stepRecorder({ log: m => logs.push(m) }, 'audit', '0.40.1', null, () => ({
    bin: '/opt/craft',
    run: '/tmp/r',
    repo: '/work',
    root: '/plugin',
  }))
  await noServe.unfinished({ cause: 'rounds' })
  assert.equal(noServe.notes(), NO_BINARY)
})

test('stepRecorder files unfinished runs with tokens and uses filedBy without invoking serve when already filed', async () => {
  /** @type {string[]} */
  const sent = []
  /** @type {string[]} */
  const logs = []
  const rec = stepRecorder(
    { log: m => logs.push(m), budget: { spent: () => 420 } },
    'audit',
    '0.40.1',
    async (_label, _title, _prompt, cmd = '') => {
      sent.push(cmd)
      return { exitCode: 0, stdout: JSON.stringify({ filed: true, lost: [] }), stderr: '' }
    },
    () => ({ bin: '/opt/craft', run: '/tmp/run', repo: '/work', root: '/plugin' }),
  )

  await rec.unfinished({ cause: 'rounds' })
  assert.equal(sent.length, 1)
  assert.equal(sent[0], "/opt/craft audit unfinished --run '/tmp/run' --cause 'rounds' --output-tokens 420")
  assert.equal(rec.notes(), '')

  await rec.unfinished({ filed: { filed: false, lost: ['the run record — disk full'] } })
  assert.equal(sent.length, 1, 'already-filed stop does not call serve again')
  assert.match(rec.notes(), /Telemetry lost[\s\S]*disk full/)
})

test('stepRecorder files refusals apart from any run directory and skips filing when refusal class is empty', async () => {
  /** @type {string[]} */
  const sent = []
  const rec = stepRecorder(
    { log: () => {} },
    'triage',
    '0.40.1',
    async (_label, _title, _prompt, cmd = '') => {
      sent.push(cmd)
      return { exitCode: 0, stdout: JSON.stringify({ filed: true, lost: [] }), stderr: '' }
    },
    () => ({ bin: '/opt/craft', run: '/tmp/existing-run', repo: '/work', root: '/plugin' }),
  )

  const report = await rec.refusal([
    ['first problem.', 'bad_arg'],
    ['second problem.', 'other_arg'],
  ])
  assert.equal(report, '## Verdict\n⚠️ INCOMPLETE — first problem. second problem.')
  assert.equal(sent.length, 1)
  assert.ok(!sent[0]?.includes('--run'), 'refusal is filed apart from any run directory')
  assert.ok(sent[0]?.includes("--cwd '/work'"))
  assert.ok(sent[0]?.includes("--refused 'bad_arg'"))

  const noClass = await rec.refusal([['only message', '']])
  assert.equal(noClass, '## Verdict\n⚠️ INCOMPLETE — only message')
  assert.equal(sent.length, 1, 'empty refusal class files nothing')
})
