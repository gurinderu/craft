// Unit tests for audit-count.mjs: CI's non-blocking dev-dependency vulnerability summary.
import assert from 'node:assert/strict'
import { execFile } from 'node:child_process'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { promisify } from 'node:util'
import { afterEach, beforeEach, test } from 'vitest'

import { run } from './audit-count.mjs'

const runFile = promisify(execFile)
const scriptPath = fileURLToPath(new URL('./audit-count.mjs', import.meta.url))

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

test('defaults to dev-audit.json in the working directory when invoked with no path argument', async () => {
  await assert.rejects(
    () => runFile(process.execPath, [scriptPath], { cwd: dir }),
    e => {
      const err = /** @type {{ code?: unknown, stdout?: unknown, stderr?: unknown }} */ (e)
      return err.code === 1 && err.stdout === '' && err.stderr === 'audit report has no integer high/critical count\n'
    },
  )

  writeReport('dev-audit.json', JSON.stringify({ metadata: { vulnerabilities: { high: 1, critical: 4 } } }))
  const ok = await runFile(process.execPath, [scriptPath], { cwd: dir })
  assert.equal(ok.stdout, '5\n')
  assert.equal(ok.stderr, '')
})
