// A step another process held the run from (content/parity/busy-refusal.json, as the binary prints it): read apart
// from every other failure, and answered by every kind's Claude Code driver as busy — no `craft <kind> recover`, no
// INCOMPLETE record — whether a round's submit or the run's resume met it.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { busyOf } from './cli-step-busy.mjs'
import { runEngine, withPlan } from './engine-harness.mjs'
import { lens, LENS_LABEL, pending, RESOLVED, writes } from './audit-engine-script.mjs'

/** @type {{ exit: number, printed: { busy: { run: string, why: string } } }} */
const PARITY = JSON.parse(readFileSync(new URL('../../content/parity/busy-refusal.json', import.meta.url), 'utf8'))

/** @param {unknown} value @param {number} [exitCode] */
const ran = (value, exitCode = 0) => ({ exitCode, stderr: '', stdout: typeof value === 'string' ? value : JSON.stringify(value) })
/** The busy line, as the binary prints it, for the run in `run`. @param {string} run */
const busy = run => ran({ busy: { ...PARITY.printed.busy, run } }, PARITY.exit)

test('the busy line the binary prints is read, and no other outcome is', () => {
  assert.deepEqual(busyOf(ran(PARITY.printed, PARITY.exit)), PARITY.printed.busy)
  for (const [name, got] of /** @type {Array<[string, unknown]>} */ ([
    ['another exit', ran(PARITY.printed, 1)],
    ['a refused argument', ran(PARITY.printed, 2)],
    ['no busy object', ran({ run: '/r' }, PARITY.exit)],
    ['a busy object off its form', ran({ busy: { run: '/r' } }, PARITY.exit)],
    ['no JSON', ran('craft: taking the run\u2019s lock', PARITY.exit)],
    ['no output', null],
  ]))
    assert.equal(busyOf(got), null, name)
})

let DIR = ''
beforeEach(() => {
  DIR = mkdtempSync(join(tmpdir(), 'craft-busy-'))
})
afterEach(() => {
  rmSync(DIR, { recursive: true, force: true })
})

/** A task whose answer goes under the test's directory. @param {string} id @param {string} run */
const taskOf = (id, run) =>
  withPlan({
    id,
    label: id,
    model: 'opus',
    kind: id,
    promptFile: `${DIR}/${id}.md`,
    schemaFile: `${DIR}/${id}.schema.json`,
    answerFile: `${run}/answers/${id}.json`,
  })
/** A task agent writing its answer file. @param {{ prompt: string }} call */
const answers = ({ prompt }) => {
  const file = /to (\/\S+\.json) \(create/.exec(prompt)?.[1]
  if (file) {
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, '{}')
  }
  return 'done'
}

/** The busy answer: the run another process holds, and to try again. @param {string} report @param {string} run */
function busyAnswered(report, run) {
  for (const said of [`could not take its step: another process holds the run in ${run} (`, 'nothing was taken, filed or marked — try again'])
    assert.ok(report.includes(said), `${said}\n${report}`)
}

/** No recovery ran and nothing was filed. @param {{ calls: Array<{ label: string }> }} run */
function untouched(run) {
  const labels = run.calls.map(c => c.label)
  for (const label of ['step:recover', 'step:recover:brief', 'step:unfinished']) assert.ok(!labels.includes(label), `${label}: ${labels.join(', ')}`)
}

test('the review: a round whose submit another process held the run from is answered busy, never recovered', async () => {
  const run = `${DIR}/run-r`
  const got = await runEngine('review', {
    args: { craftBin: '/opt/craft', repo: '/work/repo' },
    script: {
      'step:locate': ran('root=/opt/plugin\n'),
      'step:start': ran({ run, done: false, phase: 'lenses', tasks: [taskOf('lens:a', run)] }),
      lens: answers,
      'step:submit:1': busy(run),
    },
  })
  untouched(got)
  busyAnswered(got.report, run)
})

test('the review: a resume another process held the run from is answered busy, never recovered', async () => {
  const run = `${DIR}/run-r`
  const got = await runEngine('review', {
    args: { craftBin: '/opt/craft', run },
    script: { 'step:locate': ran('root=/opt/plugin\n'), 'step:resume': busy(run) },
  })
  untouched(got)
  busyAnswered(got.report, run)
})

test('the triage: a round whose submit another process held the run from is answered busy, never recovered', async () => {
  const run = `${DIR}/run-t`
  const got = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': ran('root=/p/craft\nbin=/b/craft\n'),
      'step:start': ran({ run, done: false, phase: 'gather', tasks: [taskOf('plan', run)] }),
      plan: answers,
      'step:submit:1': busy(run),
    },
  })
  untouched(got)
  busyAnswered(got.report, run)
})

test('the triage: a resume another process held the run from is answered busy, never recovered', async () => {
  const run = `${DIR}/run-t`
  const got = await runEngine('triage-findings', { args: { run }, script: { 'step:resolve': ran('root=/p/craft\nbin=/b/craft\n'), 'step:resume': busy(run) } })
  untouched(got)
  busyAnswered(got.report, run)
})

test('the audit: a round whose submit another process held the run from is answered busy, never recovered', async () => {
  const run = `${DIR}/run-a`
  const got = await runEngine('audit', {
    args: {},
    script: { 'step:resolve': RESOLVED, 'step:start': pending(run, [lens(run)]), [LENS_LABEL]: writes({ findings: [] }), 'step:submit:1': busy(run) },
  })
  untouched(got)
  busyAnswered(got.report, run)
})

test('the review: a publication another process held the run from posted nothing, and says so', async () => {
  const run = `${DIR}/run-r`
  const got = await runEngine('review', {
    args: { craftBin: '/opt/craft', run, comment: true },
    script: { 'step:locate': ran('root=/opt/plugin\n'), 'step:comment': busy(run) },
  })
  untouched(got)
  assert.ok(got.report.startsWith('## Verdict\n\n⚠️ Nothing was posted on the PR — review could not take its step: another process holds the run'), got.report)
  assert.ok(got.report.includes(`Publish it again with \`craft:review run=${run} comment=true\`.`), got.report)
})
