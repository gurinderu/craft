// The review driver's resume (`run=`, integrations/shared/cli-review-steps.mjs): the binary's refusal of a checkout that moved
// since the run started is reported plainly with no resume offered, start options beside run= are refused rather
// than ignored, and a run that gives up on its round backstop says how to resume it.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { runEngine, withPlan } from './engine-harness.mjs'

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-run-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

/** @param {unknown} value */
const ran = value => ({ exitCode: 0, stdout: JSON.stringify(value), stderr: '' })
const lens = () =>
  withPlan({
    id: 'lens-errors-r1',
    label: 'lens:errors',
    model: 'opus',
    promptFile: `${RUN}/tasks/l.md`,
    schemaFile: `${RUN}/tasks/l.schema.json`,
    answerFile: `${RUN}/answers/l.json`,
  })

test("a resume over a moved HEAD is refused in the binary's words, with no resume offered", async () => {
  const moved = 'HEAD moved since this run stopped (aaaaaaaaaaaa → bbbbbbbbbbbb); start a new review'
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN },
    script: { 'step:resume': { exitCode: 1, stdout: '', stderr: `craft: ${moved}\n` } },
  })
  assert.ok(run.report.includes(`review stopped: run=${JSON.stringify(RUN)} cannot be resumed: ${moved}.`), run.report)
  assert.doesNotMatch(run.report, /To resume it|The run is in/)
  assert.equal(run.calls.filter(c => c.label.startsWith('lens')).length, 0, 'the run is not continued')
})

test('start options beside run= are refused before anything runs, naming each', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN, comment: true, path: 'crates/a', strict: false },
    script: { 'log-run': { ok: true, output: ['wrote /store/r.json'] } },
  })
  assert.match(run.report, /review cannot honour `strict`, `path` beside run=: a resumed run goes on with the options it was started with/)
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['log-run'],
    'only the refusal is filed',
  )
  const plain = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN, repo: '/work/repo' },
    script: { 'step:resume': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve', line: 'Approve' }) },
  })
  assert.match(plain.report, /^## Verdict\n\n✅ Approve/, 'repo= and craftBin= still go with run=')
})

test('a run that gives up on its round backstop names its run and how to resume it', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', repo: '/work/repo' },
    script: { step: ran({ run: RUN, tasks: [lens()], done: false }), lens: 'done' },
  })
  assert.ok(run.report.includes(`review gave up after 51 rounds; the run is in ${RUN}. To resume it`), run.report)
  assert.ok(run.report.includes(`craft:review run=${RUN}`), run.report)
  /** @type {{ notRun?: unknown } | null} */
  const rec = JSON.parse(String(run.calls.find(c => c.label === 'log-run')?.prompt).split(/\nRECORD:\n/)[1] ?? 'null')
  assert.deepEqual(
    rec?.notRun,
    ['the craft binary did not finish the run', "stopped: the driver's round backstop was reached"],
    'the cause (realm @nick/craft, node #638)',
  )
})

test('a resume hands the binary the plugin root located now to file through, for a run started with none known', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN },
    script: {
      'step:locate': { exitCode: 0, stdout: 'root=/home/u/.claude/plugins/cache/craft/craft/9.9.9\n', stderr: '' },
      'step:resume': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve', line: 'Approve' }),
    },
  })
  const resume = run.calls.find(c => c.label === 'step:resume')
  assert.match(
    resume?.prompt ?? '',
    new RegExp(`^/opt/craft review submit --run '${RUN}' --resume --record-root '/home/u/\\.claude/plugins/cache/craft/craft/9\\.9\\.9' --agents 0`, 'm'),
  )
  assert.match(run.report, /^## Verdict\n\n✅ Approve/)
})

test("a resumed run stopped short files its record with the binary's round, scope, base and run directory", async () => {
  const pending = { run: RUN, tasks: [lens()], done: false, head: 'b264e96a', round: 2, lensScope: 'delta', base: 'ba2804eb', path: 'crates/a' }
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN, repo: '/work/repo' },
    script: { step: ran(pending), lens: 'done', 'log-run': { ok: true, output: ['wrote /store/r.json'] } },
  })
  const rec = JSON.parse(String(run.calls.find(c => c.label === 'log-run')?.prompt).split(/\nRECORD:\n/)[1] ?? 'null')
  assert.deepEqual(
    [rec.verdict, rec.round, rec.lensScope, rec.base, rec.path, rec.cliRun],
    ['INCOMPLETE', 2, 'delta', 'ba2804eb', 'crates/a', RUN],
    'the fallback names the run it stands for, so a reader folds it with the record its resume files',
  )
})

test("a resume's step logs the lines the binary hands the driver, as a start's does", async () => {
  const said =
    "⚠️ the run's launch-plan memo could not be saved in /r/host-plan.json (denied) — an agent that could not launch may be tried again, each try only costlier"
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN },
    script: {
      'step:resume': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve', line: 'Approve', hostLog: [said] }),
    },
  })
  assert.ok(run.logs.includes(said), run.logs.join('\n'))
})
