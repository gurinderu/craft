import assert from 'node:assert/strict'
import fs from 'node:fs'
import { test } from 'vitest'

import { RATE_GIVE_UP, stopNoteOf } from './cli-review-step-fields.mjs'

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
  assert.equal(stopNoteOf({ cause: 'limit', text: '' }), '')
  assert.equal(stopNoteOf(null), '')
})
