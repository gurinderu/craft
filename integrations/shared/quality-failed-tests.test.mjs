import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { failedTestsFromVitest, failedTestsSection } from './quality-failed-tests.mjs'
import { measureTests } from './quality-scripts.mjs'

/** @typedef {import('./quality-failed-tests.mjs').FailedTest} FailedTest */

/** A file of Vitest's JSON report, in the form Vitest 5 writes. @param {string} name @param {string} message @param {Record<string, unknown>[]} [tests] */
const file = (name, message, tests = []) => ({ name, status: 'failed', message, assertionResults: tests })
/** @param {string} fullName @param {string[]} failureMessages */
const failure = (fullName, ...failureMessages) => ({ status: 'failed', fullName, failureMessages })

/** The checkout's path must exist: it is resolved. */
const ROOT = fs.realpathSync(os.tmpdir())

/** @param {FailedTest[]} failures */
const section = failures => failedTestsSection('base', { status: 'ok', value: { failures } })

test('measureTests: the counts as before, and each failed test with its file from the checkout, full name and first error line', t => {
  const real = fs.mkdtempSync(path.join(ROOT, 'qf-'))
  const link = `${real}-link`
  fs.symlinkSync(real, link)
  t.onTestFinished(() => {
    fs.rmSync(link)
    fs.rmSync(real, { recursive: true })
  })
  fs.writeFileSync(path.join(real, 'package.json'), JSON.stringify({ scripts: { test: 'vitest run' } }))
  const report = {
    numPassedTests: 2,
    numFailedTests: 2,
    numPendingTests: 1,
    testResults: [
      file(`${real}/lib/load.test.mjs`, `Cannot find module './gone.mjs' imported from ${real}/lib/load.test.mjs`),
      file(`${real}/lib/hook.test.mjs`, '', [{ status: 'skipped', fullName: 'h in hook', failureMessages: [] }]),
      { ...file(`${real}/lib/fine.test.mjs`, ''), status: 'passed' },
      file(`${real}/lib/a.test.mjs`, 'after broke', [
        { status: 'passed', fullName: 'ok', failureMessages: [] },
        failure(
          'outer inner',
          `Error: ENOENT ${real}/x, file://${link}/y in ${real}, not ${real}-2/z or /mnt${real}/z\nsecond line\n    at ${real}/lib/a.test.mjs:6:29`,
        ),
        failure('thrown', '\n\nError: late'),
      ]),
    ],
  }
  /** @param {string} _cmd @param {string[]} args */
  const run = (_cmd, args) => {
    const out = args.find(a => a.startsWith('--outputFile='))?.slice('--outputFile='.length) ?? ''
    fs.writeFileSync(out, JSON.stringify(report))
    return { status: 1, stdout: '', stderr: '' }
  }
  const none = async () => null
  assert.deepEqual(measureTests(link, { run, loadEslint: none, loadSonar: none, loadWrapper: none }), {
    status: 'ok',
    value: {
      passed: 2,
      failed: 2,
      skipped: 1,
      failures: [
        { file: 'lib/a.test.mjs', name: null, error: 'after broke' },
        { file: 'lib/a.test.mjs', name: 'outer inner', error: `Error: ENOENT x, y in ., not ${real}-2/z or /mnt${real}/z` },
        { file: 'lib/a.test.mjs', name: 'thrown', error: 'Error: late' },
        { file: 'lib/hook.test.mjs', name: null, error: 'no message in the report' },
        { file: 'lib/load.test.mjs', name: null, error: "Cannot find module './gone.mjs' imported from lib/load.test.mjs" },
      ],
    },
  })
})

test('failedTestsFromVitest: colour codes, control characters and line breaks leave one plain line; a report of another form, none', () => {
  const noisy = failure('a\r\n  ```\u2028b\u0007c', '\u001b[31mred\u001b[39m\ttail\u2029next')
  const [one] = failedTestsFromVitest({ testResults: [file('a', '', [noisy])] }, ROOT)
  assert.deepEqual([one?.name, one?.error], ['a ``` b c', 'red tail'])
  for (const odd of [null, {}, { testResults: [null, { name: 1, assertionResults: 'x' }] }]) assert.deepEqual(failedTestsFromVitest(odd, ROOT), [])
})

test('failedTestsFromVitest: a first line that does not say the error is followed by the first later line that does', () => {
  const step = 'Error: cargo xtask materialize-opencode --lay: info: syncing channel updates for 1.100.1-x86_64-unknown-linux-gnu'
  const why = 'component download failed for clippy-x86_64-unknown-linux-gnu: could not rename'
  const rustup = `${step}\ninfo: downloading 6 components\ninfo: rolling back changes\n\u001b[31merror:\u001b[39m ${why}\t'${ROOT}/rh/x'\nerror: later\n    at layOut (${ROOT}/a.mjs:29:27)`
  const says = 'Error: cargo xtask: error: no matching package named `anyhow` found'
  /** @type {[string, string][]} a message, and what is kept of it */
  const cases = [
    [rustup, `${step}\nerror: ${why} 'rh/x'`],
    ['Error: build\nwarning: w\nerror[E0432]: unresolved import', 'Error: build\nerror[E0432]: unresolved import'],
    ['Error: Command failed: git fetch\nfatal: not a repository', 'Error: Command failed: git fetch\nfatal: not a repository'],
    [`${says}\nerror: later`, says],
    ['error[E0432]: unresolved\nerror: later', 'error[E0432]: unresolved'],
    ['Error: git: fatal: gone\nerror: later', 'Error: git: fatal: gone'],
    ["Error: x\n  error: 'a field of a printed object',\nerrors: 3\nan error: inside\nError: y\n    at error: (a.mjs:1:1)", 'Error: x'],
  ]
  for (const [message, error] of cases) {
    const found = failedTestsFromVitest({ testResults: [file('a', message, [failure('t', message)])] }, ROOT)
    assert.deepEqual(found, [
      { file: 'a', name: null, error },
      { file: 'a', name: 't', error },
    ])
  }
})

test('failedTestsSection: names and messages stand in a code block no line of theirs can close', () => {
  const lines = section([
    { file: '```', name: '``` | `b` <b>x</b>', error: '```' },
    { file: 'b.mjs', name: null, error: '<details> | x' },
  ])
  assert.deepEqual(lines, [
    '',
    '**Failed tests on base** (the first line of each error, and its `error:` line)',
    '',
    '```text',
    '› ``` › ``` | `b` <b>x</b>',
    '  ↳ ```',
    '› b.mjs › (the file itself, outside its tests)',
    '  ↳ <details> | x',
    '```',
  ])
})

test('failedTestsSection: 20 tests and no more, the rest counted; a long line cut, not inside a character', () => {
  /** @param {number} n @returns {FailedTest[]} */
  const many = n => Array.from({ length: n }, (_, i) => ({ file: 'a', name: `t${i}`, error: 'e' }))
  assert.deepEqual(section(many(20)).slice(-3), ['› a › t19', '  ↳ e', '```'])
  assert.deepEqual(section(many(22)).slice(-4), ['› a › t19', '  ↳ e', '… and 2 more', '```'])
  const long = section([{ file: 'a', name: 'n'.repeat(300), error: `${'e'.repeat(199)}😀 tail` }])
  assert.deepEqual(long.slice(4, 6), [`› a › ${'n'.repeat(196)}…`, `  ↳ ${'e'.repeat(199)}…`])
  const two = section([{ file: 'a', name: null, error: `${'e'.repeat(300)}\nerror: ${'w'.repeat(300)}` }])
  assert.deepEqual(two.slice(5), [`  ↳ ${'e'.repeat(200)}…`, `  ↳ error: ${'w'.repeat(193)}…`, '```'])
  assert.equal(section([{ file: 'a', name: null, error: 'e'.repeat(200) }])[5], `  ↳ ${'e'.repeat(200)}`)
})
