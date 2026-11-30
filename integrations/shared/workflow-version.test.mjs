// The JavaScript tests' readers of the record-filing call and the stamp; the gate's own are cli/xtask's.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { filesRunRecord, versionStamp } from './workflow-version.mjs'

test('logRun detection ignores lookalikes and matches real calls', () => {
  assert.equal(filesRunRecord('await logRun({})'), true)
  assert.equal(filesRunRecord('async function logRun(record) {}'), true)
  assert.equal(filesRunRecord('logRun({})'), true)
  assert.equal(filesRunRecord('x\nlogRun ({})'), true)
  assert.equal(filesRunRecord('obj.logRun(1)'), false)
  assert.equal(filesRunRecord('const notlogRun = 1'), false)
})

test('only a line-leading CRAFT_VERSION declaration is a stamp — a commented-out one is not', () => {
  assert.equal(versionStamp("return await workflow('review')\n"), null)
  assert.equal(versionStamp("// const CRAFT_VERSION = '1.2.3'"), null)
  assert.equal(versionStamp("x\nconst CRAFT_VERSION = '1.2.3'"), '1.2.3')
})
