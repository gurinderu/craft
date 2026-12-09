// Each ending `craft <kind> recover` prints (content/parity/recover-endings.json, written by
// cli/bin/craft/src/recover/tests/parity.rs) fed through the driver that acts on it — the review's and the triage's
// engines run end to end in the harness, their lost step recovered by that printed ending — and what each does with it
// pinned: the ending it answers with, that no record is filed beside the binary's, and the words it answers in, each
// read from the field of the printed ending the driver must read it from. The file's statuses are built by hand in
// cli/bin/craft/src/recover/tests/parity/cases.rs, so a field the binary's own status renames reaches this file only
// where a Rust test holds the hand-built shape to the real one: the held brief status is (cli/bin/craft/tests/recover/
// held.rs, against a review the binary held on the usage limit), the other nested fields are not. A nested field the
// file renames or reshapes (a brief status's `stopped`, a step's `filing.lost`) leaves the driver acting on another
// ending, or its words missing from the answer, and the case turns red.
import { afterAll, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { runEngine, withPlan } from './engine-harness.mjs'

/** @typedef {{ name: string, kind: string, exit?: number, printed: Record<string, any> }} ParityCase */
const PARITY = /** @type {{ cases: ParityCase[] }} */ (JSON.parse(readFileSync(new URL('../../content/parity/recover-endings.json', import.meta.url), 'utf8')))

const TASKS = mkdtempSync(join(tmpdir(), 'craft-recover-parity-'))
afterAll(() => rmSync(TASKS, { recursive: true, force: true }))

/** @param {unknown} value @param {number} [exitCode] */
const ran = (value, exitCode = 0) => ({ exitCode, stderr: '', stdout: typeof value === 'string' ? value : JSON.stringify(value) })
/** @param {string} id @param {string} run */
const taskOf = (id, run) =>
  withPlan({
    id,
    label: id,
    model: 'opus',
    kind: id,
    promptFile: `${TASKS}/${id}.md`,
    schemaFile: `${TASKS}/${id}.schema.json`,
    answerFile: `${TASKS}/${run.slice(-1)}-${id}.json`,
  })
/** A task agent writing its answer file. @param {{ prompt: string }} call */
const writes = ({ prompt }) => {
  const file = /to (\/\S+\.json) \(create/.exec(prompt)?.[1]
  if (file) {
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, '{}')
  }
  return 'done'
}
/** An ending a service agent could not copy whole, so the review asks the brief recovery. */
const CUT = { exitCode: 0, stderr: '', stdout: '{"run": "/tmp/run-r", "ending": "fin' }

/** The review engine whose first submit was lost, recovered by `printed`, exiting `exit`. @param {Record<string, any>} printed @param {number} [exit] */
const review = (printed, exit) =>
  runEngine('review', {
    args: { craftBin: '/opt/craft', repo: '/work/repo' },
    script: {
      'step:locate': ran('root=/opt/plugin\n'),
      'step:start': ran({ run: '/tmp/run-r', done: false, phase: 'lenses', tasks: [taskOf('lens:a', '/tmp/run-r')] }),
      lens: 'done',
      'step:submit:1': ran('Error: the output was cut'),
      'step:unfinished': ran({ filed: true, lost: [] }),
      ...(printed['ending'] === 'unread' ? { 'step:recover': CUT, 'step:recover:brief': ran(printed) } : { 'step:recover': ran(printed, exit) }),
    },
  })

/** The triage engine whose first submit was lost, recovered by `printed`, exiting `exit`. @param {Record<string, any>} printed @param {number} [exit] */
const triage = (printed, exit) =>
  runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': ran('root=/p/craft\nbin=/b/craft\n'),
      'step:start': ran({ run: '/tmp/run-t', done: false, phase: 'gather', tasks: [taskOf('plan', '/tmp/run-t')] }),
      plan: writes,
      'step:submit:1': null,
      'step:unfinished': ran({ filed: true, lost: [] }),
      'step:recover': ran(printed, exit),
    },
  })

/** @param {unknown} v @param {string} at @returns {string} */
const text = (v, at) => {
  assert.ok(typeof v === 'string' && v.length > 0, `the printed ending holds no text at ${at}`)
  return v
}
const TELEMETRY_LOST = '## ⚠️ Telemetry lost'
const STOP_TEXT = /** @param {Record<string, any>} b */ b => `stopped: usage limit reached (${text(b['stop']?.['text'], 'brief.stop.text')})`
const PENDING = /** @param {Record<string, any>} f */ f => `the records of ${String(f['pending'])} stopped part(s) of the run`

/**
 * What each case's answer says, read from the printed ending, and whether it carries a telemetry section.
 * @type {Record<string, (p: Record<string, any>) => { says: string[], lost: boolean, never?: string[] }>}
 */
const EXPECTED = {
  'a review the binary finished': p => ({ says: [`⛔ ${text(p['step']?.['line'], 'step.line')}`], lost: false }),
  'a review whose refile failed': p => ({ says: [`- ${text(p['step']?.['filing']?.['lost']?.[0], 'step.filing.lost')}`], lost: true }),
  'a review read in brief': p => ({ says: [`⛔ ${text(p['brief']?.['line'], 'brief.line')}`, text(p['brief']?.['report'], 'brief.report')], lost: false }),
  'a review read in brief whose writes did not all land': p => ({
    says: [text(p['brief']?.['filing']?.['lost']?.[0], 'brief.filing.lost'), PENDING(p['brief']?.['filing'] ?? {})],
    lost: true,
  }),
  'a review held stopped, read in brief': p => ({ says: [STOP_TEXT(p['brief'] ?? {}), 'craft:review run=/tmp/run-r'], lost: false }),
  'a review held stopped whose writes did not all land, read in brief': p => ({
    says: [STOP_TEXT(p['brief'] ?? {}), text(p['brief']?.['filing']?.['lost']?.[0], 'brief.filing.lost'), PENDING(p['brief']?.['filing'] ?? {})],
    lost: true,
  }),
  'a review held stopped on the request rate, read in brief': p => ({
    says: [`stopped: ${text(p['brief']?.['stop']?.['text'], 'brief.stop.text')}`, 'craft:review run=/tmp/run-r'],
    lost: false,
    never: ['usage limit'],
  }),
  'a review finished with no step kept': p => ({ says: [`(${text(p['verdict'], 'verdict')}; its report is ${text(p['report'], 'report')})`], lost: true }),
  'a review the binary did not finish': p => ({
    says: [`(the binary reports ${text(p['standing'], 'standing')})`, text(p['filed']?.['lost']?.[0], 'filed.lost')],
    lost: true,
  }),
  'a review whose status cannot be read': p => ({ says: [text(p['failure'], 'failure')], lost: false }),
  'a triage the binary finished': p => ({ says: [text(p['step']?.['planFile'], 'step.planFile')], lost: false }),
  'a triage whose refile handed out work': p => ({ says: [text(p['why'], 'why')], lost: false }),
  'a triage whose start a stop cut during its gate': p => ({
    says: [p['gateCut'] === true ? 'its start was cut short while the mechanical gate ran' : 'gateCut', text(p['filed']?.['lost']?.[0], 'filed.lost')],
    lost: true,
  }),
  'a triage the binary did not finish after the pace gave up on the request rate': p => ({
    says: [text(p['phase'], 'phase'), text(p['filed']?.['lost']?.[0], 'filed.lost')],
    lost: true,
  }),
  'a triage held stopped on the request rate': p => ({
    says: [`stopped: ${text(p['step']?.['stopped']?.['text'], 'step.stopped.text')}`],
    lost: false,
    never: ['usage limit'],
  }),
  'a triage whose status cannot be read': p => ({ says: [text(p['failure'], 'failure')], lost: false }),
  'a triage whose run another process holds past the wait': p => ({
    says: [
      `could not take its step: another process holds the run in ${text(p['busy']?.['run'], 'busy.run')} (${text(p['busy']?.['why'], 'busy.why')}); nothing was taken, filed or marked`,
    ],
    lost: false,
  }),
}

test('every ending the binary prints has its driver expectation, and every expectation its ending', () => {
  assert.deepEqual(PARITY.cases.map(c => c.name).sort(), Object.keys(EXPECTED).sort())
})

for (const c of PARITY.cases) {
  test(`${c.kind}: ${c.name} — the driver acts on the ending as the binary printed it`, async () => {
    const expected = EXPECTED[c.name]
    assert.ok(expected, c.name)
    const { says, lost, never = [] } = expected(c.printed)
    const run = await (c.kind === 'review' ? review(c.printed, c.exit) : triage(c.printed, c.exit))
    const labels = run.calls.map(x => x.label)
    assert.ok(labels.includes('step:recover'), labels.join(', '))
    assert.ok(!labels.includes('step:unfinished'), `the binary's recovery filed what is filed; the driver files nothing: ${labels.join(', ')}`)
    for (const line of says) assert.ok(run.report.includes(line), `${c.name}: says ${JSON.stringify(line)}\n${run.report}`)
    for (const words of never) assert.ok(!run.report.includes(words), `${c.name}: never says ${JSON.stringify(words)}\n${run.report}`)
    assert.equal(run.report.includes(TELEMETRY_LOST), lost, `${c.name}: a telemetry section only for a write that did not land\n${run.report}`)
  })
}

test('a review whose recovery another process held the run from is answered busy, nothing filed', async () => {
  const held = PARITY.cases.find(c => c.exit !== undefined)
  assert.ok(held)
  const printed = { busy: { ...held.printed['busy'], run: '/tmp/run-r' } }
  const run = await review(printed, held.exit)
  const labels = run.calls.map(x => x.label)
  for (const never of ['step:recover:brief', 'step:unfinished']) assert.ok(!labels.includes(never), labels.join(', '))
  assert.ok(run.report.includes('review could not take its step: another process holds the run in /tmp/run-r ('), run.report)
  assert.ok(run.report.includes('nothing was taken, filed or marked'), run.report)
  assert.ok(!run.report.includes('Status recovery failed'), run.report)
})

test('a review whose brief recovery another process held the run from is answered busy, nothing filed', async () => {
  const held = PARITY.cases.find(c => c.exit !== undefined)
  assert.ok(held)
  const busy = { busy: { ...held.printed['busy'], run: '/tmp/run-r' } }
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', repo: '/work/repo' },
    script: {
      'step:locate': ran('root=/opt/plugin\n'),
      'step:start': ran({ run: '/tmp/run-r', done: false, phase: 'lenses', tasks: [taskOf('lens:a', '/tmp/run-r')] }),
      lens: 'done',
      'step:submit:1': ran('Error: the output was cut'),
      'step:unfinished': ran({ filed: true, lost: [] }),
      'step:recover': CUT,
      'step:recover:brief': ran(busy, held.exit),
    },
  })
  const labels = run.calls.map(x => x.label)
  assert.ok(labels.includes('step:recover:brief'), labels.join(', '))
  assert.ok(!labels.includes('step:unfinished'), labels.join(', '))
  assert.ok(run.report.includes('review could not take its step: another process holds the run in /tmp/run-r ('), run.report)
  assert.ok(run.report.includes("the recovery's first ask ran before it, so it may already have stopped the run, filed its record and marked it"), run.report)
  assert.ok(!run.report.includes('nothing was taken, filed or marked'), run.report)
  assert.ok(!run.report.includes('Status recovery failed'), run.report)
})
