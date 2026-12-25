// Direct unit tests for cli-audit-answer.mjs: audit verdict formatting, incomplete signaling, and notes.
import assert from 'node:assert/strict'
import { test } from 'vitest'

import { finishedAuditAnswer } from './cli-audit-answer.mjs'

/** @param {Partial<import('./cli-audit-step.mjs').AuditFinished>} [overrides] @returns {import('./cli-audit-step.mjs').AuditFinished} */
const makeStep = (overrides = {}) => ({
  run: '/tmp/audit',
  done: true,
  verdict: 'Approve',
  report: '/tmp/audit/report.md',
  recordFile: '',
  unread: { count: 0, file: '' },
  unjudged: 0,
  unverifiedLow: { count: 0, file: '' },
  dimensionsNotRun: [],
  stopped: false,
  line: '',
  resume: '',
  degraded: [],
  notes: [],
  filing: null,
  stopFiling: null,
  ...overrides,
})

test('renders a clean Approve audit without INCOMPLETE or resume instructions', () => {
  const out = finishedAuditAnswer(makeStep())
  assert.ok(
    out.startsWith(
      '## Audit\n\nVerdict: Approve\n\nThe report is /tmp/audit/report.md — read that file for the findings (run /tmp/audit).\n\nCounts: unread=0 file(s), unjudged=0 finding(s), unverifiedLow=0 finding(s).',
    ),
  )
  assert.ok(out.includes('craft:addressing-findings'))
  assert.doesNotMatch(out, /INCOMPLETE|To resume|Dimensions NOT RUN|Ran weaker|The unread files|The unverified Low/)
})

test('delegates stopped runs to stoppedAnswer', () => {
  const out = finishedAuditAnswer(makeStep({ stopped: true, line: 'stopped: usage limit reached (daily)' }))
  assert.match(out, /^## Audit\n\n⚠️ INCOMPLETE — stopped: usage limit reached \(daily\)/)
  assert.ok(out.includes('craft:audit run=/tmp/audit'))
})

test('marks incomplete on INCOMPLETE verdict, unread files, or unjudged findings and lists files when present', () => {
  const byUnread = finishedAuditAnswer(
    makeStep({
      unread: { count: 2, file: '/tmp/audit/unread.txt' },
      unverifiedLow: { count: 3, file: '/tmp/audit/unverified.md' },
    }),
  )
  assert.ok(byUnread.includes('⚠️ INCOMPLETE — verdict Approve: the audit did not read or judge all of what it was given.'))
  assert.ok(byUnread.includes('The unread files are listed in /tmp/audit/unread.txt.'))
  assert.ok(byUnread.includes('The unverified Low and Info findings are listed in /tmp/audit/unverified.md.'))
  assert.ok(byUnread.includes('craft:audit run=/tmp/audit'))

  const byUnjudged = finishedAuditAnswer(
    makeStep({ unjudged: 1, unread: { count: 0, file: '/tmp/audit/ignored.txt' }, unverifiedLow: { count: 0, file: '/tmp/audit/ignored2.md' } }),
  )
  assert.ok(byUnjudged.includes('⚠️ INCOMPLETE — verdict Approve'))
  assert.doesNotMatch(byUnjudged, /ignored\.txt|ignored2\.md/)

  const byVerdict = finishedAuditAnswer(makeStep({ verdict: 'Block (INCOMPLETE)' }))
  assert.ok(byVerdict.includes('⚠️ INCOMPLETE — verdict Block (INCOMPLETE)'))
})

test('includes sanitized gate line, dimensions NOT RUN, degraded notes, and resume hint when resume is set', () => {
  const out = finishedAuditAnswer(
    makeStep({
      verdict: 'Warning',
      line: 'Gate line\nsecond line',
      resume: 'craft audit submit --run /tmp/audit --resume',
      dimensionsNotRun: ['security\ncheck', 'perf'],
      degraded: ['fallback\nagent', 'slow'],
      notes: ['extra note'],
    }),
  )
  assert.ok(out.includes('Verdict: Warning\n\nGate line second line\n\nThe report is'))
  assert.ok(out.includes('Dimensions NOT RUN: security check; perf.'))
  assert.ok(out.includes('Ran weaker than asked: fallback agent; slow'))
  assert.ok(out.includes('craft:audit run=/tmp/audit'))
  assert.ok(out.includes('extra note'))
})
