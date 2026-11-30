import { test } from 'vitest'
import assert from 'node:assert/strict'
import { isReviewRun } from './run-record.mjs'

test('a review run is one named review or cli-review, whichever driver filed it', () => {
  assert.equal(isReviewRun({ name: 'review' }), true)
  assert.equal(isReviewRun({ name: 'cli-review' }), true)
  assert.equal(isReviewRun({ name: 'triage-findings' }), false)
  assert.equal(isReviewRun(null), false)
  assert.equal(isReviewRun(undefined), false)
})
