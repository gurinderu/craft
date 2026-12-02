import { test } from 'vitest'
import assert from 'node:assert/strict'
import { fileUnfinished, unfinishedCommand } from './cli-step-unfinished.mjs'
import { RECORD_WAITS } from './review-coverage.mjs'

/** @type {import('./cli-step-unfinished.mjs').Unfinished} */
const stopped = { run: '/run', repo: '/repo', version: '1.0.0', root: '/plugin', via: '', tokens: 12.4, cause: 'limit' }

test('unfinished commands quote runless arguments and keep stored run provenance on resume', () => {
  assert.equal(unfinishedCommand("'/craft bin'", 'audit', stopped), "'/craft bin' audit unfinished --run '/run' --cause 'limit' --output-tokens 12")
  const refused = { run: '', repo: "/it's repo", version: '1.0.0', root: '/plugin', via: 'parent', tokens: null, refused: 'invalid:base' }
  assert.equal(
    unfinishedCommand("'/craft'", 'triage', refused),
    "'/craft' triage unfinished --cwd '/it'\\''s repo' --craft-version '1.0.0' --record-root '/plugin' --via 'parent' --refused 'invalid:base'",
  )
})

test('every malformed or unexplained unfinished filing is reported as a lost record', async () => {
  for (const answer of [
    { filed: false, lost: [] },
    { filed: 'yes', lost: [] },
    { filed: true },
    { filed: true, lost: [7] },
    { filed: true, lost: ['  '] },
    { filed: false, lost: [], why: '' },
    { filed: false, lost: [], why: '  ' },
    null,
  ]) {
    /** @type {Array<[string, string, boolean]>} */
    const losses = []
    await fileUnfinished(
      async () => ({ stdout: JSON.stringify(answer), exitCode: 0 }),
      (...loss) => losses.push(loss),
      "'/craft'",
      'review',
      stopped,
    )
    assert.equal(losses.length, 1, JSON.stringify(answer))
    assert.equal(losses[0]?.[0], 'the run record')
    assert.equal(losses[0][2], false)
  }
})

test('filed, explicitly skipped, lost and partially filed outcomes retain their distinction', async () => {
  for (const [answer, expected] of [
    [{ filed: true, lost: [] }, []],
    [{ filed: false, lost: [], why: 'the run was filed already' }, []],
    [{ filed: false, lost: ['the run record — index refused'] }, [['the run record', 'index refused', false]]],
    [{ filed: true, lost: ['the run directory (the record itself landed) — missing'] }, [['the run directory (the record itself landed)', 'missing', true]]],
    [
      { filed: false, lost: [], pending: '/s/.filing-intents/r.json', why: 'waits at /s/.filing-intents/r.json — jq -j .record <intent> > <detail>' },
      [[RECORD_WAITS, 'waits at /s/.filing-intents/r.json — jq -j .record <intent> > <detail>', true]],
    ],
  ]) {
    /** @type {Array<[string, string, boolean]>} */
    const losses = []
    await fileUnfinished(
      async () => ({ stdout: JSON.stringify(answer), exitCode: 0 }),
      (...loss) => losses.push(loss),
      "'/craft'",
      'review',
      stopped,
    )
    assert.deepEqual(losses, expected)
  }
})

test('a failed, stopped or throwing service cannot silently lose the unfinished record', async () => {
  for (const got of [{ exitCode: 1, stdout: '', stderr: 'denied' }, { limit: '1310' }, null, new Error('service died')]) {
    /** @type {Array<[string, string, boolean]>} */
    const losses = []
    await fileUnfinished(
      async () => {
        if (got instanceof Error) throw got
        return got
      },
      (...loss) => losses.push(loss),
      "'/craft'",
      'triage',
      stopped,
    )
    assert.equal(losses.length, 1)
    assert.equal(losses[0]?.[2], false)
  }
})
