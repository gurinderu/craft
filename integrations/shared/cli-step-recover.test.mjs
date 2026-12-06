// How a driver reads the ending `craft <kind> recover` printed (integrations/shared/cli-step-recover.mjs): each ending
// with its fields, and anything else — not read, not JSON, an ending it does not name, or one off its form — as none.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { recoveredOf } from './cli-step-recover.mjs'
import { busyOf } from './cli-step-busy.mjs'

/** @param {unknown} v */
const ran = v => ({ exitCode: 0, stderr: '', stdout: JSON.stringify(v) })

test('each ending the binary prints is read with its fields', () => {
  assert.deepEqual(recoveredOf(ran({ run: '/r', ending: 'finished', step: { done: true } })), { ending: 'finished', step: { done: true } })
  assert.deepEqual(recoveredOf(ran({ ending: 'unread', brief: { verdict: 'Block' } })), { ending: 'unread', brief: { verdict: 'Block' } })
  assert.deepEqual(recoveredOf(ran({ ending: 'unrecorded', verdict: 'Block', report: '/r/report.md' })), {
    ending: 'unrecorded',
    verdict: 'Block',
    report: '/r/report.md',
  })
  const filed = { filed: true, lost: [] }
  assert.deepEqual(recoveredOf(ran({ ending: 'stopped', cause: 'limit', standing: 'round 2', phase: 'verify', gateCut: true, filed })), {
    ending: 'stopped',
    standing: 'round 2',
    phase: 'verify',
    gateCut: true,
    filed,
  })
  assert.deepEqual(recoveredOf(ran({ ending: 'stopped', standing: 7 })), { ending: 'stopped', standing: '', phase: '', gateCut: false, filed: undefined })
  assert.deepEqual(recoveredOf(ran({ ending: 'unknown', cause: 'step', failure: 'gone' })), { ending: 'unknown', failure: 'gone' })
})

test('an output that names no ending it knows, or one off its form, is none', () => {
  for (const got of [
    null,
    { exitCode: 1, stdout: '', stderr: 'x' },
    { exitCode: 0, stdout: 'cut', stderr: '' },
    ran([1]),
    ran({ ending: 'constructor' }),
    ran({ ending: 'toString' }),
    ran({ ending: 'finished', step: 'x' }),
    ran({ ending: 'unread' }),
    ran({ step: {} }),
  ])
    assert.equal(recoveredOf(got), null, JSON.stringify(got))
})

/** @typedef {{ name: string, kind: string, exit?: number, printed: Record<string, unknown> }} ParityCase */
/** The endings the binary prints (content/parity/recover-endings.json, written by cli/bin/craft/src/recover/tests/parity.rs). */
const PARITY = /** @type {{ cases: ParityCase[] }} */ (JSON.parse(readFileSync(new URL('../../content/parity/recover-endings.json', import.meta.url), 'utf8')))

// Only the reader's top-level copy is held here: an `unread` brief status or a `finished` step passes through whole, so
// its nested fields are held where the drivers act on them (integrations/shared/cli-step-recover-drivers.test.mjs).
test('each ending the binary prints is read, every top-level field taken as the binary printed it', () => {
  const endings = new Set()
  for (const c of PARITY.cases) {
    // A recovery another process held the run from prints the busy line a step prints, and no ending.
    if (c.exit !== undefined) {
      const got = { exitCode: c.exit, stderr: '', stdout: JSON.stringify(c.printed) }
      assert.deepEqual(busyOf(got), c.printed['busy'], `${c.name}: busy`)
      assert.equal(recoveredOf(got), null, `${c.name}: no ending`)
      continue
    }
    const read = recoveredOf(ran(c.printed))
    assert.ok(read, `${c.name}: read`)
    endings.add(read.ending)
    for (const [field, value] of Object.entries(read)) assert.deepEqual(value, c.printed[field], `${c.name}: ${field}`)
    // The run and the record's cause are the binary's to keep; every other top-level field it prints the reader takes.
    const unread = Object.keys(c.printed).filter(f => !(f in read) && f !== 'run' && f !== 'cause')
    assert.deepEqual(unread, [], `${c.name}: printed but not read`)
  }
  assert.deepEqual([...endings].sort(), ['finished', 'stopped', 'unknown', 'unread', 'unrecorded'], 'every ending has its example')
})
