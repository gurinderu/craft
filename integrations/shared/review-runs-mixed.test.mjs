// A store that holds review runs of both drivers: the JS engine's `review`, the Rust CLI's under its interim name
// `cli-review`, and the CLI's once it carries the name (`review`, `driver: 'cli'`). The population readers count all
// three; the chain readers keep the JS chain to itself.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { isReviewRun } from './run-record.mjs'

test('isReviewRun takes either name', () => {
  assert.deepEqual(
    ['review', 'cli-review', 'rust-audit', undefined].map(name => isReviewRun({ name })),
    [true, true, false, false],
  )
  assert.equal(isReviewRun(null), false)
})
