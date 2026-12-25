import assert from 'node:assert/strict'
import fs from 'node:fs'
import { test } from 'vitest'

import {
  RATE_GIVE_UP,
  chainOf,
  findingsOf,
  heldOf,
  isObject,
  publicationOf,
  roundOf,
  stepText,
  stopNoteOf,
  strings,
  telemetryOf,
} from './cli-review-step-fields.mjs'

const parity = JSON.parse(fs.readFileSync(new URL('../../content/parity/stop-causes.json', import.meta.url), 'utf8'))

test("the request rate's give-up is the binary's, as its rate cause files it (content/parity/stop-causes.json)", () => {
  assert.equal(`stopped: ${RATE_GIVE_UP}`, parity.causes.rate)
})

test("a stop on the request rate's give-up is said in its own words, never as the usage limit (realm @nick/craft, node #921)", () => {
  const rate = `${RATE_GIVE_UP}: ERROR: 429 Too Many Requests`
  assert.equal(stopNoteOf({ cause: 'limit', text: rate }), `stopped: ${rate}`)
  assert.equal(stopNoteOf({ cause: 'limit', text: 'weekly' }), 'stopped: usage limit reached (weekly)')
  assert.equal(stopNoteOf({ cause: 'limit', text: `weekly; ${RATE_GIVE_UP}` }), `stopped: usage limit reached (weekly; ${RATE_GIVE_UP})`)
  assert.equal(stopNoteOf({ cause: 'deaths', text: 'all died' }), 'stopped: all died')
  assert.equal(stopNoteOf({ cause: 'other', text: 'ignored' }), '')
  assert.equal(stopNoteOf({ cause: 'limit', text: '' }), '')
  assert.equal(stopNoteOf({ cause: 'limit', text: 123 }), '')
  assert.equal(stopNoteOf(null), '')
})

test('basic guards isObject, stepText, and strings filter unexpected shapes', () => {
  assert.equal(isObject({}), true)
  assert.equal(isObject(null), false)
  assert.equal(isObject([]), false)
  assert.equal(isObject('x'), false)

  assert.equal(stepText('hello'), 'hello')
  assert.equal(stepText(42), '')

  assert.deepEqual(strings(['a', 1, 'b', null]), ['a', 'b'])
  assert.deepEqual(strings('not-array'), [])
})

test('findingsOf normalizes finding rows and skips non-object entries', () => {
  assert.deepEqual(findingsOf('not-array'), [])
  assert.deepEqual(findingsOf([null, 'bad', { severity: 'High', file: 'a.mjs', line: 12, title: 'Bug', ruleId: 'R1', tier: 'confirmed' }, { line: 3.5 }]), [
    { severity: 'High', file: 'a.mjs', line: 12, title: 'Bug', ruleId: 'R1', tier: 'confirmed' },
    { severity: '', file: '', line: 0, title: '', ruleId: '', tier: '' },
  ])
})

test('heldOf accepts only positive integer counts with non-blank file paths', () => {
  assert.deepEqual(heldOf({ count: 3, file: '/tmp/low.md' }), { count: 3, file: '/tmp/low.md' })
  assert.equal(heldOf({ count: 0, file: '/tmp/low.md' }), null)
  assert.equal(heldOf({ count: -1, file: '/tmp/low.md' }), null)
  assert.equal(heldOf({ count: 1.5, file: '/tmp/low.md' }), null)
  assert.equal(heldOf({ count: 2, file: '   ' }), null)
  assert.equal(heldOf({ count: 2, file: 123 }), null)
  assert.equal(heldOf(null), null)
})

test('chainOf and roundOf default round, scope, ledger rows, and reReview', () => {
  assert.deepEqual(chainOf({ round: 3, lensScope: 'delta' }), { round: 3, lensScope: 'delta' })
  assert.deepEqual(chainOf({ round: 0, lensScope: 'other' }), { round: 1, lensScope: 'full' })
  assert.deepEqual(chainOf({ round: 1.5 }), { round: 1, lensScope: 'full' })

  assert.deepEqual(
    roundOf({
      round: 2,
      lensScope: 'delta',
      reReview: { prior: 1 },
      ledger: [
        'skip',
        {
          file: 'x.mjs',
          line: 9,
          symbol: 'fn',
          severity: 'Medium',
          tier: 'confirmed',
          disposition: 'fixed',
          source: 'lens',
          ruleId: 'R2',
          title: 'T',
          why: 'W',
          toolRule: 'clippy::x',
          sources: ['a'],
          deferral: { id: 'd1' },
        },
        { line: 2.5, disposition: '', toolRule: '', sources: 'bad', deferral: 'bad' },
      ],
    }),
    {
      round: 2,
      lensScope: 'delta',
      reReview: { prior: 1 },
      ledger: [
        {
          file: 'x.mjs',
          line: 9,
          symbol: 'fn',
          severity: 'Medium',
          tier: 'confirmed',
          disposition: 'fixed',
          source: 'lens',
          ruleId: 'R2',
          title: 'T',
          why: 'W',
          toolRule: 'clippy::x',
          sources: ['a'],
          deferral: { id: 'd1' },
        },
        {
          file: '',
          line: 0,
          symbol: '',
          severity: '',
          tier: '',
          disposition: 'open',
          source: '',
          ruleId: '',
          title: '',
          why: '',
        },
      ],
    },
  )

  assert.deepEqual(roundOf({ ledger: 'none', reReview: [] }), { round: 1, lensScope: 'full', ledger: null, reReview: null })
})

test('publicationOf and telemetryOf keep valid objects/arrays/numbers and null everything else', () => {
  assert.deepEqual(publicationOf({ sorting: { doubtful: 1 }, memoryContradictions: { count: 2 }, prComments: { posted: 3 } }), {
    sorting: { doubtful: 1 },
    memoryContradictions: { count: 2 },
    prComments: { posted: 3 },
  })
  assert.deepEqual(publicationOf({ sorting: [], memoryContradictions: null, prComments: 'x' }), {
    sorting: null,
    memoryContradictions: null,
    prComments: null,
  })

  assert.deepEqual(
    telemetryOf({
      dimensions: [{ id: 'd1' }, 'skip'],
      verification: { confirmed: 1 },
      lensRounds: [{ round: 1 }, null],
      seedYield: { a: 1 },
      unattributedYield: { b: 2 },
      unattributedConfirmed: 0,
    }),
    {
      dimensions: [{ id: 'd1' }],
      verification: { confirmed: 1 },
      lensRounds: [{ round: 1 }],
      seedYield: { a: 1 },
      unattributedYield: { b: 2 },
      unattributedConfirmed: 0,
    },
  )

  assert.deepEqual(
    telemetryOf({
      dimensions: 'bad',
      verification: [],
      lensRounds: 'bad',
      seedYield: null,
      unattributedYield: 'x',
      unattributedConfirmed: Number.POSITIVE_INFINITY,
    }),
    {
      dimensions: [],
      verification: null,
      lensRounds: null,
      seedYield: null,
      unattributedYield: null,
      unattributedConfirmed: null,
    },
  )
})
