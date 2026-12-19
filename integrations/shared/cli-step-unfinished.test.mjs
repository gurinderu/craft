import { test } from 'vitest'
import assert from 'node:assert/strict'
import { fileUnfinished, filedBy, unfinishedCommand } from './cli-step-unfinished.mjs'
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

test('a lost step says what the driver saw of it, the binary choosing its cause (realm @nick/craft, node #731)', () => {
  const { cause: _cause, ...where } = stopped
  assert.equal(
    unfinishedCommand("'/craft'", 'review', { ...where, lost: 'start', harness: true, limit: "it's hit" }),
    "'/craft' review unfinished --run '/run' --lost 'start' --harness --limit 'it'\\''s hit' --output-tokens 12",
  )
  assert.equal(
    unfinishedCommand("'/craft'", 'review', { ...where, lost: 'step', harness: false, limit: '' }),
    "'/craft' review unfinished --run '/run' --lost 'step' --output-tokens 12",
  )
})

test("a filing the binary's recovery did itself is noted as a filing it was asked for is", () => {
  for (const [filed, expected] of /** @type {Array<[unknown, Array<[string, string, boolean]>]>} */ ([
    [{ filed: true, lost: [] }, []],
    [{ filed: false, lost: ['the run record — index refused'] }, [['the run record', 'index refused', false]]],
    [{ filed: 'no' }, [['the run record', 'the binary\'s answer was not {filed, lost}: {"filed":"no"}', false]]],
  ])) {
    /** @type {Array<[string, string, boolean]>} */
    const losses = []
    filedBy((...loss) => losses.push(loss), filed)
    assert.deepEqual(losses, expected)
  }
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

test('a filing another process held the run from is said not filed now, never an answer the binary did not give', async () => {
  /** @type {Array<[string, string, boolean]>} */
  const losses = []
  const busy = {
    busy: { run: '/held/run', why: "taking the run's lock in /held/run: writing /held/run/host-observed.lock: another step held it for over 45s" },
  }
  await fileUnfinished(
    async () => ({ stdout: JSON.stringify(busy), stderr: '', exitCode: 75 }),
    (...loss) => losses.push(loss),
    "'/craft'",
    'triage',
    stopped,
  )
  assert.deepEqual(losses, [
    [
      'the run record',
      `not filed now: another process holds the run in /held/run (${busy.busy.why}); that process's own record, or a later resume, files what this stop leaves`,
      false,
    ],
  ])
})

test('a round-link failure in unlinked is noted apart and never reported as lost telemetry', async () => {
  /** @type {Array<[string, string, boolean]>} */
  const losses = []
  /** @type {string[]} */
  const unlinked = []
  const answer = {
    filed: true,
    lost: [],
    unlinked: 'the round link of this run was not left: disk full',
  }
  await fileUnfinished(
    async () => ({ stdout: JSON.stringify(answer), exitCode: 0 }),
    (...loss) => losses.push(loss),
    "'/craft'",
    'review',
    stopped,
    line => unlinked.push(line),
  )
  assert.deepEqual(losses, [])
  assert.deepEqual(unlinked, ['the round link of this run was not left: disk full'])

  /** @type {Array<[string, string, boolean]>} */
  const recoveredLosses = []
  /** @type {string[]} */
  const recoveredUnlinked = []
  filedBy(
    (...loss) => recoveredLosses.push(loss),
    answer,
    line => recoveredUnlinked.push(line),
  )
  assert.deepEqual(recoveredLosses, [])
  assert.deepEqual(recoveredUnlinked, ['the round link of this run was not left: disk full'])
})
