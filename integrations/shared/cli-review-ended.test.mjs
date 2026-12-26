// Direct unit tests for cli-review-ended.mjs: unread recovery detection, brief status parsing, and unrecorded wording.
import assert from 'node:assert/strict'
import { test } from 'vitest'

import { briefOf, endingUnread, unrecordedWhy } from './cli-review-ended.mjs'

const REFUSED = { exitCode: 1, stdout: '', stderr: 'Permission for this action was denied. Denied command: craft review recover' }

test('endingUnread flags missing, truncated, or non-JSON-object outputs while keeping failures and limits on their own paths', () => {
  assert.equal(endingUnread(null), true)
  assert.equal(endingUnread(undefined), true)
  assert.equal(endingUnread({}), true)
  assert.equal(endingUnread({ cut: 'truncated after page 2' }), true)
  assert.equal(endingUnread({ exitCode: 0, stdout: 'not-json', stderr: '' }), true)
  assert.equal(endingUnread({ exitCode: 0, stdout: '[]', stderr: '' }), true)
  assert.equal(endingUnread({ exitCode: 0, stdout: '42', stderr: '' }), true)
  assert.equal(endingUnread({ exitCode: 0, stdout: '{"ending":"finished"}', stderr: '' }), false)
  assert.equal(endingUnread({ exitCode: 1, stdout: '', stderr: 'boom' }), false)
  assert.equal(endingUnread({ limit: 'weekly' }), false)
  assert.equal(endingUnread(REFUSED), false)
  assert.equal(endingUnread({ ...REFUSED, run: '/tmp/run-1' }), true)
})

test('briefOf parses a full brief status and defaults missing or ill-typed optional fields', () => {
  const full = briefOf({
    run: '/tmp/run',
    report: '/tmp/run/report.md',
    verdict: 'Warning',
    line: 'Warning — one medium finding',
    stopped: true,
    done: true,
    stop: { cause: 'limit', text: 'daily' },
    degraded: ['fallback lens', 42],
    worktree: 'in worktree /tmp/wt',
    prComments: { posted: 1 },
    sorting: { doubtful: 2 },
    filing: { record: 'filed', lost: ['checkpoint — locked', null], pending: 3 },
  })
  assert.deepEqual(full, {
    run: '/tmp/run',
    report: '/tmp/run/report.md',
    verdict: 'Warning',
    line: 'Warning — one medium finding',
    stopped: true,
    done: true,
    record: 'filed',
    stopNote: 'stopped: usage limit reached (daily)',
    degradedNotes: ['fallback lens'],
    worktree: 'in worktree /tmp/wt',
    prComments: { posted: 1 },
    sorting: { doubtful: 2 },
    lost: ['checkpoint — locked'],
    pending: 3,
  })

  const minimal = briefOf({
    run: '/tmp/run',
    report: '/tmp/run/report.md',
    verdict: 'Approve',
    line: 'bad\u0007control',
    stopped: 'yes',
    done: 1,
    prComments: [],
    sorting: 'bad',
    filing: { record: 9, pending: 0 },
  })
  assert.deepEqual(minimal, {
    run: '/tmp/run',
    report: '/tmp/run/report.md',
    verdict: 'Approve',
    line: 'Approve',
    stopped: false,
    done: false,
    record: '',
    stopNote: '',
    degradedNotes: [],
    worktree: '',
    prComments: null,
    sorting: null,
    lost: [],
    pending: 0,
  })
})

test('briefOf falls back to verdict on empty line, rejects non-positive/float pending, and rejects missing required fields', () => {
  const emptyLine = briefOf({
    run: '/tmp/run',
    report: '/tmp/run/report.md',
    verdict: 'Block',
    line: '',
    filing: { pending: -2 },
  })
  assert.ok(emptyLine)
  assert.equal(emptyLine.line, 'Block')
  assert.equal(emptyLine.pending, 0)

  const floatPending = briefOf({
    run: '/tmp/run',
    report: '/tmp/run/report.md',
    verdict: 'Block',
    filing: { pending: 1.5 },
  })
  assert.equal(floatPending?.pending, 0)

  assert.equal(briefOf({ run: 'relative', report: '/tmp/r.md', verdict: 'Approve' }), null)
  assert.equal(briefOf({ run: '/tmp/run', report: 'relative.md', verdict: 'Approve' }), null)
  assert.equal(briefOf({ run: '/tmp/run', report: '/tmp/r.md', verdict: 123 }), null)
})

test('unrecordedWhy names verdict and report or falls back when either is empty', () => {
  assert.equal(
    unrecordedWhy({ verdict: 'Block', report: '/tmp/report.md' }),
    'the craft binary finished the run (Block; its report is /tmp/report.md) but kept no finished step to file its record from, so the run store has no record of it',
  )
  assert.equal(
    unrecordedWhy({ verdict: '', report: '' }),
    'the craft binary finished the run (no verdict; its report is not named) but kept no finished step to file its record from, so the run store has no record of it',
  )
})
