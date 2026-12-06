// The JavaScript tests' reader of the stamp; the gate's own is cli/xtask's.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { versionStamp } from './workflow-version.mjs'

test('only a line-leading CRAFT_VERSION declaration is a stamp — a commented-out one is not', () => {
  assert.equal(versionStamp("return await workflow('review')\n"), null)
  assert.equal(versionStamp("// const CRAFT_VERSION = '1.2.3'"), null)
  assert.equal(versionStamp("x\nconst CRAFT_VERSION = '1.2.3'"), '1.2.3')
})
