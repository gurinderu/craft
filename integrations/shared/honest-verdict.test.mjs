// The one verdict rule (realm @nick/craft, node #299): never Approve over what did not run.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { honestVerdict } from './honest-verdict.mjs'

test('honestVerdict: nothing missing leaves the verdict as it came', () => {
  assert.equal(honestVerdict('Approve', []), 'Approve')
  assert.equal(honestVerdict('Approve (PARTIAL COVERAGE)', []), 'Approve (PARTIAL COVERAGE)')
  assert.equal(honestVerdict('Block', undefined), 'Block')
  assert.equal(honestVerdict('Warning', ['', '  ']), 'Warning', 'blank entries are not a gap')
})

test('honestVerdict: a green verdict over a gap is INCOMPLETE, never Approve', () => {
  for (const v of ['Approve', 'Approve (INCOMPLETE)', 'Healthy', 'Clean', '', null]) {
    assert.equal(honestVerdict(v, ['safety lens died']), 'INCOMPLETE', String(v))
  }
})

test('honestVerdict: a red verdict keeps its findings and is marked once', () => {
  assert.equal(honestVerdict('Block', ['x']), 'Block (INCOMPLETE)')
  assert.equal(honestVerdict('Warning (INCOMPLETE)', ['x']), 'Warning (INCOMPLETE)')
  assert.equal(honestVerdict('INCOMPLETE (detect died)', ['x']), 'INCOMPLETE (detect died)')
})
