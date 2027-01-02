// The unit tests' own time limits: Vitest reads 0 as no limit, and a test or hook that waits forever would then hold
// the gate for good.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import config from './config/vitest.config.mjs'

test('every test and every hook has a finite time limit', () => {
  for (const setting of /** @type {const} */ (['testTimeout', 'hookTimeout'])) {
    const limit = config.test?.[setting]
    assert.ok(limit !== undefined && Number.isFinite(limit) && limit > 0, `${setting}: ${limit}`)
  }
})
