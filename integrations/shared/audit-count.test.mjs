// Unit tests for audit-count.mjs: CI's non-blocking dev-dependency vulnerability summary.
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { afterEach, beforeEach, test } from 'vitest'

import { run } from './audit-count.mjs'

let dir = ''

beforeEach(() => {
  dir = mkdtempSync(join(tmpdir(), 'craft-audit-count-'))
})

afterEach(() => {
  rmSync(dir, { recursive: true, force: true })
})

/** @param {string} name @param {string} text */
const writeReport = (name, text) => {
  const file = join(dir, name)
  writeFileSync(file, text, 'utf8')
  return file
}

test('sums integer high and critical counts and exits 0', () => {
  const file = writeReport('ok.json', JSON.stringify({ metadata: { vulnerabilities: { high: 2, critical: 3 } } }))
  assert.deepEqual(run([file]), { exitCode: 0, stdout: ['5'], stderr: [] })

  const zero = writeReport('zero.json', JSON.stringify({ metadata: { vulnerabilities: { high: 0, critical: 0 } } }))
  assert.deepEqual(run([zero]), { exitCode: 0, stdout: ['0'], stderr: [] })
})

test('exits 1 with a diagnostic when the report is missing, malformed, or lacks integer counts', () => {
  const expected = { exitCode: 1, stdout: [], stderr: ['audit report has no integer high/critical count'] }
  assert.deepEqual(run([join(dir, 'absent.json')]), expected)
  assert.deepEqual(run([]), expected)
  /** @type {[string, string][]} */
  const cases = [
    ['bad-json.json', '{not json'],
    ['array.json', '[]'],
    ['no-meta.json', '{}'],
    ['no-vulns.json', JSON.stringify({ metadata: {} })],
    ['string-high.json', JSON.stringify({ metadata: { vulnerabilities: { high: '2', critical: 1 } } })],
    ['missing-critical.json', JSON.stringify({ metadata: { vulnerabilities: { high: 2 } } })],
    ['float-sum.json', JSON.stringify({ metadata: { vulnerabilities: { high: 1.5, critical: 0 } } })],
  ]
  for (const [name, content] of cases) {
    assert.deepEqual(run([writeReport(name, content)]), expected, name)
  }
})
