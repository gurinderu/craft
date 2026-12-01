// The audit engine's arguments read for `craft audit start` (integrations/shared/cli-audit-options.mjs) and the start's
// command line (integrations/shared/cli-audit-commands.mjs): every refusal at once with its class, the paths as given,
// the budgets as the digits the binary reads.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { readAuditOptions } from './cli-audit-options.mjs'
import { auditStart, auditStartTimeout } from './cli-audit-commands.mjs'

/** @param {Record<string, unknown>} a */
const options = a => {
  const read = readAuditOptions(a)
  assert.ok('options' in read, JSON.stringify(read))
  return read.options
}

test('one path, a list of paths, or none: each as given, a number read as its digits', () => {
  assert.deepEqual(options({ path: 'src' }).paths, ['src'])
  assert.deepEqual(options({ path: ['src', 'lib dir', '-dash'] }).paths, ['src', 'lib dir', '-dash'])
  assert.deepEqual(options({ path: 7 }).paths, ['7'])
  assert.deepEqual(options({}).paths, [])
  assert.deepEqual(options({ path: null }).paths, [], 'null is absent, as for every optional argument')
})

test('the budgets are the digits the binary reads, from a number or a string', () => {
  const o = options({ batchBytes: 150000, lensAgents: ' 4 ' })
  assert.deepEqual([o.batchBytes, o.lensAgents], ['150000', '4'])
  assert.deepEqual([options({}).batchBytes, options({}).lensAgents], ['', ''])
  assert.deepEqual([options({ batchBytes: null, lensAgents: null }).batchBytes, options({ lensAgents: null }).lensAgents], ['', ''])
})

for (const [key, value] of Object.entries({ batchBytes: 0, lensAgents: -1 }))
  test(`${key}=${value} is refused with the budget class`, () => {
    const read = readAuditOptions({ [key]: value })
    assert.ok('refused' in read)
    assert.deepEqual(
      read.refused.map(([, cls]) => cls),
      ['a budget argument refused — not a positive whole number, nothing ran'],
    )
  })

for (const value of ['', ' ', '1.5', 'ten', true, [3], '0x10', '1e3', 1.5])
  test(`a budget of ${JSON.stringify(value)} is refused, for either budget`, () => {
    for (const key of ['batchBytes', 'lensAgents']) assert.ok('refused' in readAuditOptions({ [key]: value }), key)
  })

for (const value of ['', ' ', ['src', ''], 'a\tb', ['ok', { p: 1 }], [], true])
  test(`path=${JSON.stringify(value)} is refused`, () => {
    const read = readAuditOptions({ path: value })
    assert.ok('refused' in read, JSON.stringify(read))
    assert.match(read.refused[0]?.[1] ?? '', /^`path` refused/)
  })

test('every refusal at once: an unknown argument, start options beside run=, a bad budget and a relative repo', () => {
  const read = readAuditOptions({ run: '/r/run', path: 'src', batchBytes: 'x', repo: 'rel', depth: 'light' })
  assert.ok('refused' in read)
  assert.equal(read.refused.length, 4, JSON.stringify(read.refused))
  assert.match(read.refused[0]?.[0] ?? '', /audit cannot honour `depth`/)
  assert.match(read.refused[1]?.[0] ?? '', /`path`, `batchBytes` beside run=/)
  assert.match(read.refused[2]?.[0] ?? '', /^batchBytes="x" refused/)
  assert.match(read.refused[3]?.[0] ?? '', /^repo="rel" refused/)
})

test('a resume keeps its repository and binary options, with no start options', () => {
  const o = options({ run: '/r/run', repo: '/repo', craftRoot: '/root', craftBin: '/bin/craft' })
  assert.deepEqual([o.run, o.repo, o.craftRoot, o.craftBin, o.paths], ['/r/run', '/repo', '/root', '/bin/craft', []])
})

test('the start quotes each path whole after `--path=`, so a path with a quote or a leading dash stays one value', () => {
  const o = options({ path: ["it's", '-x'], repo: '/w' })
  assert.equal(auditStart('/b/craft', o, '9.9.9', '', ''), `/b/craft audit start --cwd '/w' --path='it'\\''s' --path='-x' --gate-budget '540' --record '9.9.9'`)
})

test('a start option given as null beside run= is absent, not refused', () => {
  for (const extra of [{ path: null }, { batchBytes: null }, { lensAgents: null }]) {
    const read = readAuditOptions({ run: '/r/run', ...extra })
    assert.ok('options' in read, JSON.stringify([extra, read]))
  }
})

test('gate is true when absent or null and false only as given; false starts the binary with --no-gate', () => {
  assert.deepEqual([options({}).gate, options({ gate: null }).gate, options({ gate: true }).gate, options({ gate: false }).gate], [true, true, true, false])
  assert.equal(auditStart('/b/craft', options({ gate: false, repo: '/w' }), '9.9.9', '', ''), `/b/craft audit start --cwd '/w' --no-gate --record '9.9.9'`)
  assert.doesNotMatch(auditStart('/b/craft', options({ repo: '/w' }), '9.9.9', '', ''), /--no-gate/)
})

for (const value of ['off', 'false', 0, 1, []])
  test(`gate=${JSON.stringify(value)} is refused with the gate class, never read as a gate asked for`, () => {
    const read = readAuditOptions({ gate: value })
    assert.ok('refused' in read, JSON.stringify(read))
    assert.deepEqual(
      read.refused.map(([, cls]) => cls),
      ['`gate` refused — not true or false, nothing ran'],
    )
  })

test('gate beside run= is refused as a start option: a resume never runs the gate again', () => {
  const read = readAuditOptions({ run: '/r/run', gate: false })
  assert.ok('refused' in read)
  assert.match(read.refused[0]?.[0] ?? '', /`gate` beside run=/)
})

test('the start runs in one foreground Bash call of 600000 ms, the most the Bash tool takes, its gate given a budget inside it', () => {
  const timeout = auditStartTimeout()
  assert.match(timeout, /^in one Bash call with a timeout of 600000 ms \(/)
  const start = auditStart('/b/craft', options({ repo: '/w' }), '9.9.9', '', '')
  const budget = /--gate-budget '(\d+)'/.exec(start)
  assert.ok(budget, start)
  const seconds = Number(budget[1])
  assert.equal(seconds, 540)
  assert.ok(seconds * 1000 < 600000, 'the gate leaves the call time to list the files and print its step')
  assert.ok(timeout.includes(`up to ${seconds} s`), timeout)
})

test('dimensions is true when absent or null and false only as given; false starts the binary with --no-dimensions', () => {
  assert.deepEqual([options({}).dimensions, options({ dimensions: null }).dimensions, options({ dimensions: false }).dimensions], [true, true, false])
  assert.equal(
    auditStart('/b/craft', options({ dimensions: false, gate: false, repo: '/w' }), '9.9.9', '', ''),
    `/b/craft audit start --cwd '/w' --no-gate --no-dimensions --record '9.9.9'`,
  )
  for (const value of ['off', 0, []]) {
    const read = readAuditOptions({ dimensions: value })
    assert.ok('refused' in read, JSON.stringify(read))
    assert.deepEqual(
      read.refused.map(([, cls]) => cls),
      ['`dimensions` refused — not true or false, nothing ran'],
    )
  }
  const resumed = readAuditOptions({ run: '/r/run', dimensions: false })
  assert.ok('refused' in resumed)
  assert.match(resumed.refused[0]?.[0] ?? '', /`dimensions` beside run=/)
})
