// Direct unit tests for cli-review-verdict.mjs: verdict glyphs, PR comments, degraded/stopped notes, and unread answers.
import assert from 'node:assert/strict'
import { test } from 'vitest'

import { DEGRADED_LINE, UNREAD_FINDINGS, finishedAnswer, resumeHint, stoppedAnswer, unreadAnswer } from './cli-review-verdict.mjs'

/** @param {Partial<import('./cli-review-verdict.mjs').Finished>} [overrides] @returns {import('./cli-review-verdict.mjs').Finished} */
const makeFinished = (overrides = {}) => ({
  run: '/tmp/run',
  report: '/tmp/run/report.md',
  verdict: 'Approve',
  line: '',
  degraded: false,
  ...overrides,
})

test('finishedAnswer marks verdicts with the right glyph and leaves already-marked lines alone', () => {
  assert.match(finishedAnswer(makeFinished({ verdict: 'Approve' })), /^## Verdict\n\n✅ Approve\n/)
  assert.match(finishedAnswer(makeFinished({ verdict: 'Block', line: 'Block — 1 High' })), /^## Verdict\n\n⛔ Block — 1 High\n/)
  assert.match(finishedAnswer(makeFinished({ verdict: 'Warning' })), /^## Verdict\n\n⚠️ Warning\n/)
  assert.match(finishedAnswer(makeFinished({ line: 'Approve (INCOMPLETE)' })), /^## Verdict\n\n⚠️ Approve \(INCOMPLETE\)\n/)
  assert.match(finishedAnswer(makeFinished({ line: 'Approve (PARTIAL COVERAGE)' })), /^## Verdict\n\n⚠️ Approve \(PARTIAL COVERAGE\)\n/)
  assert.match(finishedAnswer(makeFinished({ line: '✅ Approve — already marked' })), /^## Verdict\n\n✅ Approve — already marked\n/)
})

test('finishedAnswer renders PR comments, doubtful counts, worktree, degraded notes, stopNote deduplication, and memorySections', () => {
  const full = finishedAnswer(
    makeFinished({
      verdict: 'Warning',
      line: 'Warning — review finished',
      worktree: 'Reviewed in worktree /tmp/wt',
      degraded: true,
      degradedNotes: ['lens fell back\nto default'],
      stopNote: 'stopped: usage limit reached (daily)',
      stopped: true,
      memorySections: '  ## Memory\n\n1 item set aside  ',
      prComments: { posted: 1, already: 0, requested: 2, reason: 'rate limited', error: 'HTTP 403' },
      sorting: { doubtful: 3 },
      findings: [{ severity: 'High', file: 'a.mjs', line: 5, title: 'Bug', ruleId: 'R1', tier: 'confirmed' }],
    }),
    'custom-driver',
  )

  assert.ok(full.includes('⚠️ PR comments: 1 of 2 defect(s) posted, 0 already on the PR — rate limited (gh: HTTP 403).'))
  assert.ok(full.includes('Doubtful: 3 finding(s) held back from the PR'))
  assert.ok(full.includes('Reviewed in worktree /tmp/wt.'))
  assert.ok(full.includes(`${DEGRADED_LINE}\n- lens fell back to default`))
  assert.ok(full.includes('stopped: usage limit reached (daily).'))
  assert.ok(full.includes('custom-driver'))
  assert.ok(full.includes('## Memory\n\n1 item set aside\n\n## Findings'))

  const cleanPost = finishedAnswer(
    makeFinished({
      prComments: { posted: 1, already: 1, requested: 2, reason: 'all on PR', error: '' },
      sorting: { doubtful: 0 },
    }),
  )
  assert.ok(cleanPost.includes('\n\nPR comments: 1 of 2 defect(s) posted, 1 already on the PR — all on PR.'))
  assert.doesNotMatch(cleanPost, /Doubtful:|⚠️ PR comments:/)

  const sameErr = finishedAnswer(
    makeFinished({
      prComments: { posted: 0, already: 0, requested: 0, reason: 'gh failed', error: 'gh failed' },
    }),
  )
  assert.ok(sameErr.includes('⚠️ PR comments: 0 of 0 defect(s) posted, 0 already on the PR — gh failed.'))
  assert.doesNotMatch(sameErr, /\(gh:/)

  const dupStop = finishedAnswer(
    makeFinished({
      line: 'INCOMPLETE — stopped: usage limit reached (daily)',
      stopNote: 'stopped: usage limit reached (daily)',
      stopped: true,
    }),
  )
  assert.equal(dupStop.split('stopped: usage limit reached (daily)').length - 1, 1, 'stopNote already in line is not repeated')
})

test('unreadAnswer, stoppedAnswer, and resumeHint escape quotes and format unread findings', () => {
  const hint = resumeHint("/tmp/it's-a-run")
  assert.ok(hint.includes("craft review submit --run '/tmp/it'\\''s-a-run' --resume"))
  assert.ok(hint.includes("craft:review run=/tmp/it's-a-run"))

  const unread = unreadAnswer({
    run: '/tmp/run',
    report: '/tmp/run/report.md',
    verdict: 'Block',
    line: 'Block — big diff',
    stopped: true,
    done: true,
    record: 'filed',
    stopNote: 'stopped: all died',
    degradedNotes: ['fallback used'],
    worktree: 'in /tmp/wt',
    prComments: null,
    sorting: null,
    lost: [],
    pending: 0,
  })
  assert.match(unread, /^## Verdict\n\n⛔ Block — big diff\n/)
  assert.ok(unread.includes("The run's finished step could not be read back whole"))
  assert.ok(unread.includes(DEGRADED_LINE))
  assert.ok(unread.includes(`## Findings\n\n${UNREAD_FINDINGS} — the report /tmp/run/report.md lists them.`))

  const stopped = stoppedAnswer('line 1\nline 2')
  assert.equal(stopped, '## Verdict\n\n⚠️ INCOMPLETE — line 1\n    line 2')
})
