// Direct unit tests for cli-audit-step.mjs: finished audit step parsing and validation.
import assert from 'node:assert/strict'
import { test } from 'vitest'

import { auditFinished } from './cli-audit-step.mjs'

test('auditFinished parses a complete finished step and trims verdict and filters blank dimensions', () => {
  const res = auditFinished({
    run: '/tmp/audit',
    report: '/tmp/audit/report.md',
    verdict: '  Warning  ',
    unread: { count: 4, file: '/tmp/audit/unread.txt' },
    unjudged: 2,
    unverifiedLow: { count: 5, file: '/tmp/audit/unverified.md' },
    dimensionsNotRun: ['security', '   ', '', 99, 'perf'],
  })
  assert.ok('step' in res)
  assert.equal(res.step.verdict, 'Warning')
  assert.equal(res.step.report, '/tmp/audit/report.md')
  assert.deepEqual(res.step.unread, { count: 4, file: '/tmp/audit/unread.txt' })
  assert.equal(res.step.unjudged, 2)
  assert.deepEqual(res.step.unverifiedLow, { count: 5, file: '/tmp/audit/unverified.md' })
  assert.deepEqual(res.step.dimensionsNotRun, ['security', 'perf'])
})

test('auditFinished rejects a non-stopped step missing a report or verdict, and allows a stopped step without either', () => {
  assert.deepEqual(auditFinished({ run: '/tmp/audit', verdict: 'Approve' }), { error: 'a finished step names no report file' })
  assert.deepEqual(auditFinished({ run: '/tmp/audit', report: 'relative.md', verdict: 'Approve' }), {
    error: 'a finished step names no report file',
  })
  assert.deepEqual(auditFinished({ run: '/tmp/audit', report: '/tmp/audit/report.md', verdict: '   ' }), {
    error: 'a finished step names no verdict',
  })
  const stopped = auditFinished({ run: '/tmp/audit', stopped: { cause: 'limit', text: 'weekly' }, line: 'stopped: usage limit reached (weekly)' })
  assert.ok('step' in stopped)
  assert.equal(stopped.step.stopped, true)
  assert.equal(stopped.step.report, '')
  assert.equal(stopped.step.verdict, '')
})

test('auditFinished defaults non-positive, unsafe, or non-numeric counts and non-array dimensions', () => {
  const res = auditFinished({
    run: '/tmp/audit',
    report: '/tmp/audit/report.md',
    verdict: 'Approve',
    unread: { count: 0, file: 'rel.txt' },
    unjudged: -3,
    unverifiedLow: { count: Number.MAX_SAFE_INTEGER + 1, file: '/tmp/u.md' },
    dimensionsNotRun: 'not-an-array',
  })
  assert.ok('step' in res)
  assert.deepEqual(res.step.unread, { count: 0, file: '' })
  assert.equal(res.step.unjudged, 0)
  assert.deepEqual(res.step.unverifiedLow, { count: 0, file: '/tmp/u.md' })
  assert.deepEqual(res.step.dimensionsNotRun, [])

  const badCounts = auditFinished({
    run: '/tmp/audit',
    report: '/tmp/audit/report.md',
    verdict: 'Approve',
    unread: 'bad',
    unjudged: 1.5,
    unverifiedLow: null,
  })
  assert.ok('step' in badCounts)
  assert.deepEqual(badCounts.step.unread, { count: 0, file: '' })
  assert.equal(badCounts.step.unjudged, 0)
  assert.deepEqual(badCounts.step.unverifiedLow, { count: 0, file: '' })
})
