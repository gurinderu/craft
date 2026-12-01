// The review driver's `path` scope and its stop on the account's usage limit (integrations/shared/cli-review-limit.mjs,
// integrations/shared/cli-review-steps.mjs), driven with scripted agents as integrations/shared/cli-review-engine.test.mjs drives the loop; and the
// driver's `## Verdict` answer read back the way rust-audit reads a nested review's (integrations/shared/rust-audit-verdict.mjs).
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { runEngine, withPlan } from './engine-harness.mjs'
import { limitWatch } from './cli-review-limit.mjs'
import { limitInReport, deathsInReport } from './limit-report.mjs'
import { reviewResult } from './rust-audit-verdict.mjs'
import { finishedAnswer, stoppedAnswer } from './cli-review-verdict.mjs'

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-run-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

const LIMIT = "You've hit your limit · resets 3am (Europe/Berlin)"
const RATE = '429 Too Many Requests: rate limited, please try again'
// A sustained rate-limit refusal, as the host's error event says it (realm @nick/craft, node #715),
// and what the matcher keeps of it.
const MAX_RATE_EVENT =
  '{"error":{"data":{"isRetryable":false,"message":"Claude Max rate limit reached. Wait a moment and try again.","metadata":{"url":"https://gateway.example/v1/messages"},"responseBody":"{\\"type\\":\\"error\\"}"}},"type":"error"}'
const MAX_RATE_LINE = MAX_RATE_EVENT.slice(0, 200)

/** @param {string} id @param {string} label */
const task = (id, label) =>
  withPlan({
    id,
    label,
    model: 'opus',
    promptFile: `${RUN}/tasks/${id}.md`,
    schemaFile: `${RUN}/tasks/${id}.schema.json`,
    answerFile: `${RUN}/answers/${id}.json`,
  })
/** @param {unknown} value */
const ran = value => ({ exitCode: 0, stdout: JSON.stringify(value), stderr: '' })
/** @param {object[]} tasks */
const pending = tasks => ran({ run: RUN, tasks, done: false })
/** The binary's finished step, its verdict line `line`. @param {string} verdict @param {string} line */
const finished = (verdict, line) => ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict, line })
const args = { repo: '/work/repo', craftBin: '/opt/craft' }
/** The prompt of the call labelled `label`. @param {{ calls: { label: string, prompt: string }[] }} run @param {string} label */
const promptOf = (run, label) => run.calls.find(c => c.label === label)?.prompt ?? ''

test('the watch: limit text thrown or answered short stops, a transient 429 does not, and no task is sent after it', async () => {
  const watch = limitWatch()
  const rate = watch.tasks(async () => {
    throw new Error(RATE)
  })
  await assert.rejects(rate('p'), /429/, 'an ordinary throw stands')
  assert.equal(watch.seen(), '')
  assert.equal(await watch.tasks(async () => 'done')('p'), 'done')
  assert.equal(
    await watch.tasks(async () => {
      throw new Error(`agent failed\n${LIMIT}`)
    })('p'),
    null,
  )
  assert.equal(watch.seen(), LIMIT)
  let sent = 0
  assert.equal(
    await watch.tasks(async () => {
      sent++
      return 'done'
    })('p'),
    null,
  )
  assert.equal(sent, 0, 'no task agent is dispatched once the limit is seen')
  assert.equal(await watch.service(async () => 'ran')('p'), 'ran', 'the submit that reports it still runs')
  const short = limitWatch()
  assert.equal(await short.tasks(async () => LIMIT)('p'), null)
  assert.equal(short.seen(), LIMIT)
  const long = limitWatch()
  const report = `${'x'.repeat(400)}\n${LIMIT}`
  assert.equal(await long.tasks(async () => report)('p'), report, 'a long answer that talks about limits is no limit')
})

test('path= reaches the binary as --path; a path that is no string is refused before anything runs', async () => {
  const run = await runEngine('review', {
    args: { ...args, path: 'crates/a' },
    script: { 'step:start': finished('Approve', 'Approve') },
  })
  assert.match(promptOf(run, 'step:start'), /\/opt\/craft review start --cwd '\/work\/repo' --path 'crates\/a' --record '[^']+' --paged$/m)
  const refused = await runEngine('review', { args: { ...args, path: ['crates/a'] }, script: { 'log-run': { ok: true, output: ['wrote /store/r.json'] } } })
  assert.match(refused.report, /INCOMPLETE — review: path=\["crates\/a"\] is not a path\. Nothing ran\./)
  assert.deepEqual(
    refused.calls.map(c => c.label),
    ['log-run'],
  )
})

test('limit text from a task stops the run at once: the submit says --limit, and the answer carries the stop', async () => {
  const line = `INCOMPLETE — stopped: usage limit reached (${LIMIT}). Resume once the limit resets: \`craft review submit --run '${RUN}' --resume\``
  const run = await runEngine('review', {
    args,
    script: {
      'step:start': pending([task('lens-errors-r1', 'lens:errors'), task('lens-intent-r1', 'lens:intent')]),
      lens: () => {
        throw new Error(LIMIT)
      },
      'step:submit:1': finished('INCOMPLETE', line),
    },
  })
  const submit = promptOf(run, 'step:submit:1').split('\n\n')[1]
  assert.match(
    String(submit),
    new RegExp(
      `^/opt/craft review submit --run '${RUN}' --limit 'You'\\\\''ve hit your limit · resets 3am \\(Europe/Berlin\\)' --agents 2 --output-tokens \\d+ --output-tokens-scope turn-delta --paged$`,
    ),
  )
  assert.ok(
    run.logs.some(l => l.startsWith(`⛔ usage limit reached (${LIMIT})`)),
    run.logs.join('\n'),
  )
  assert.equal(limitInReport(run.report), LIMIT, 'a parent reads the stop back from the answer')
  assert.equal(reviewResult('review:core', run.report).verdict, 'Warning')
})

test("a sustained rate-limit refusal stops the run the same way: --limit carries the host's line, and the answer reads back", async () => {
  const line = `INCOMPLETE — stopped: usage limit reached (${MAX_RATE_LINE}). Resume once the limit resets: \`craft review submit --run '${RUN}' --resume\``
  const run = await runEngine('review', {
    args,
    script: {
      'step:start': pending([task('lens-errors-r1', 'lens:errors'), task('lens-intent-r1', 'lens:intent')]),
      lens: () => {
        throw new Error(MAX_RATE_EVENT)
      },
      'step:submit:1': finished('INCOMPLETE', line),
    },
  })
  const submit = String(promptOf(run, 'step:submit:1').split('\n\n')[1])
  assert.ok(
    submit.startsWith(`/opt/craft review submit --run '${RUN}' --limit '${MAX_RATE_LINE}' --agents `) &&
      / --output-tokens \d+ --output-tokens-scope turn-delta --paged$/.test(submit),
    submit,
  )
  assert.ok(
    run.logs.some(l => l.startsWith(`⛔ usage limit reached (${MAX_RATE_LINE})`)),
    run.logs.join('\n'),
  )
  assert.equal(limitInReport(run.report), MAX_RATE_LINE, 'a parent reads the stop back from the answer')
  assert.ok(!run.calls.some(c => c.label === 'step:submit:2'), 'the run is over: no second submit')
})

test('a transient 429 is an ordinary death: no --limit, and the binary asks for the answer again', async () => {
  const lens = task('lens-errors-r1', 'lens:errors')
  const run = await runEngine('review', {
    args,
    script: {
      'step:start': pending([lens]),
      lens: () => {
        throw new Error(RATE)
      },
      'step:submit:1': pending([lens]),
      'step:submit:2': finished('Approve', 'Approve'),
    },
  })
  assert.doesNotMatch(promptOf(run, 'step:submit:1'), /--limit/)
  assert.equal(run.calls.filter(c => c.label === 'lens:errors').length, 2, 'asked again')
})

/** The resume line an answer gives for the run in RUN. */
const hint = () => `the Workflow \`craft:review run=${RUN}\`, or the binary \`craft review submit --run '${RUN}' --resume\``

test('a submit that dies on the limit itself stops the run with the limit note, the run directory and how to resume it', async () => {
  const run = await runEngine('review', {
    args,
    script: {
      'step:start': pending([task('lens-errors-r1', 'lens:errors')]),
      lens: () => LIMIT,
      'step:submit:1': () => {
        throw new Error(LIMIT)
      },
    },
  })
  assert.equal(limitInReport(run.report), LIMIT, run.report)
  // The limit's note already says the run stopped: the line tells it once, as the binary's own line does.
  assert.ok(run.report.includes(`INCOMPLETE — stopped: usage limit reached (${LIMIT})`), run.report)
  assert.doesNotMatch(run.report, /stopped: stopped:/)
  assert.ok(run.report.includes(`The run is in ${RUN}.`), run.report)
  assert.ok(run.report.includes(hint()), run.report)
})

for (const [name, at] of /** @type {const} */ ([
  ['the start step', { 'step:start': () => LIMIT }],
  ['a resume step', { 'step:resume': () => LIMIT }],
])) {
  test(`${name} whose service agent answers the limit's text says the stop once, in the words a parent reads it by`, async () => {
    const run = await runEngine('review', { args: 'step:resume' in at ? { ...args, run: RUN } : args, script: at })
    assert.equal(limitInReport(run.report), LIMIT, run.report)
    assert.ok(run.report.includes(`INCOMPLETE — stopped: usage limit reached (${LIMIT})`), run.report)
    assert.doesNotMatch(run.report, /stopped: stopped:/)
  })
}

test("a submit whose service agent comes back null — the limit's live form, no text — names the run and how to resume it", async () => {
  const run = await runEngine('review', {
    args,
    script: {
      'step:start': pending([task('lens-errors-r1', 'lens:errors')]),
      lens: () => 'done',
      'step:submit:1': null,
    },
  })
  assert.match(run.report, /INCOMPLETE — review stopped: the service agent returned no command output\./)
  assert.ok(run.report.includes(`The run is in ${RUN}.`), run.report)
  assert.ok(run.report.includes(hint()), run.report)
})

test('a resume whose service agent comes back null is no bad directory: it names the run, how to resume it, and files no record', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN },
    script: { 'step:resume': null },
  })
  assert.doesNotMatch(run.report, /cannot be resumed/)
  assert.match(run.report, /the service agent returned no command output/)
  assert.ok(run.report.includes(hint()), run.report)
  assert.ok(run.report.includes("No run record was filed: the resumed run's repository is unknown"), run.report)
  assert.ok(!run.calls.some(c => /^(checkpoint|log-run)/.test(c.label)), 'no record under the session checkout')
  const keyed = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN, repo: '/work/repo' },
    script: { 'step:resume': null, 'log-run': { ok: true, output: ['wrote /store/r.json'] } },
  })
  assert.ok(
    keyed.calls.some(c => c.label.startsWith('log-run') && c.prompt.includes('/work/repo')),
    'filed under the repo given',
  )
})

test('a resume whose own submit dies on the limit reports the limit and how to resume, not a bad directory', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN },
    script: {
      'step:resume': () => {
        throw new Error(LIMIT)
      },
    },
  })
  assert.equal(limitInReport(run.report), LIMIT, run.report)
  assert.doesNotMatch(run.report, /cannot be resumed/)
  assert.ok(run.report.includes(hint()), run.report)
})

test('a resumed run is resumed with --resume, and the record of a resume the binary never finished keyed to the repository the run reviews', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN },
    script: {
      'step:resume': ran({ run: RUN, tasks: [task('lens-errors-r1', 'lens:errors')], done: false, repo: '/work/other' }),
      lens: () => 'done',
      'step:submit:1': { exitCode: 2, stdout: '', stderr: 'craft: cut' },
      'log-run': { ok: true, output: ['wrote /store/r.json'] },
    },
  })
  assert.match(
    promptOf(run, 'step:resume'),
    / --resume --agents 0 --output-tokens \d+ --output-tokens-scope turn-delta --paged$/m,
    "a new segment of the binary's telemetry, counted from nothing",
  )
  assert.doesNotMatch(promptOf(run, 'step:submit:1'), /--resume/, 'only the resuming submit is marked')
  assert.ok(promptOf(run, 'log-run').includes('/work/other'), promptOf(run, 'log-run'))
  assert.ok(!promptOf(run, 'log-run').includes('/work/repo'))
})

test("a start the binary never finished in craft's own worktree of the PR files its record against that worktree", async () => {
  const worktree = '/h/.craft/worktrees/r/pr-7-abc'
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', repo: '/work/repo', pr: 7 },
    script: {
      'step:start': ran({ run: RUN, tasks: [task('lens-errors-r1', 'lens:errors')], done: false, repo: worktree }),
      lens: () => 'done',
      'step:submit:1': { exitCode: 2, stdout: '', stderr: 'craft: cut' },
      'log-run': { ok: true, output: ['wrote /store/r.json'] },
    },
  })
  assert.ok(promptOf(run, 'log-run').includes(worktree), promptOf(run, 'log-run'))
  assert.ok(!promptOf(run, 'log-run').includes('/work/repo'), "not the user's checkout")
})

test("rust-audit's reviewResult reads every answer the driver gives", () => {
  const base = { run: RUN, report: `${RUN}/report.md`, degraded: false }
  const read = (/** @type {string} */ answer) => reviewResult('review:core', answer)
  assert.equal(read(finishedAnswer({ ...base, verdict: 'Approve', line: 'Approve' })).verdict, 'Approve')
  assert.equal(read(finishedAnswer({ ...base, verdict: 'Block', line: 'Block' })).verdict, 'Block')
  assert.equal(read(finishedAnswer({ ...base, verdict: 'Warning', line: 'Warning' })).verdict, 'Warning')
  const partial = read(finishedAnswer({ ...base, verdict: 'Approve (PARTIAL COVERAGE)', line: 'Approve (PARTIAL COVERAGE) — 1 file(s) …' }))
  assert.equal(partial.verdict, 'Warning')
  const dead = finishedAnswer({
    ...base,
    verdict: 'INCOMPLETE',
    line: "INCOMPLETE — stopped: every agent dispatched in lens round 1 died with no answer, most likely the account's usage limit or an outage. Resume once agents answer again: `craft review submit --run '/r' --resume`",
  })
  assert.equal(read(dead).verdict, 'Warning')
  assert.match(read(dead).summary, /uncovered, not clean/)
  assert.equal(deathsInReport(dead), 'every agent dispatched in lens round 1 died with no answer')
  assert.equal(read(stoppedAnswer('review stopped at round 1: the step names no run directory.')).verdict, 'Warning')
})

test('a run stopped on the limit, resumed through the driver with run=, reaches done', async () => {
  const lens = task('lens-errors-r1', 'lens:errors')
  const stoppedStep = ran({
    run: RUN,
    done: true,
    report: `${RUN}/report.md`,
    verdict: 'INCOMPLETE',
    line: `INCOMPLETE — stopped: usage limit reached (${LIMIT}). Resume once the limit resets: \`craft review submit --run '${RUN}' --resume\``,
    stopped: { cause: 'limit', text: LIMIT },
    resume: `craft review submit --run '${RUN}' --resume`,
  })
  const stopped = await runEngine('review', {
    args,
    script: {
      'step:start': pending([lens]),
      lens: () => {
        throw new Error(LIMIT)
      },
      'step:submit:1': stoppedStep,
    },
  })
  assert.ok(stopped.report.includes(hint()), stopped.report)

  const resumed = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN },
    script: {
      'step:resume': pending([lens]),
      lens: () => 'done',
      'step:submit:1': finished('Approve', 'Approve'),
    },
  })
  assert.equal(promptOf(resumed, 'step:start'), '', 'no new run is started')
  assert.match(
    String(promptOf(resumed, 'step:resume').split('\n\n')[1]),
    new RegExp(`^/opt/craft review submit --run '${RUN}' --resume --agents 0 --output-tokens \\d+ --output-tokens-scope turn-delta --paged$`),
  )
  assert.equal(resumed.calls.filter(c => c.label === 'lens:errors').length, 1, 'the held task handed out again')
  assert.match(resumed.report, /^## Verdict\n\n✅ Approve\n/)
  assert.doesNotMatch(resumed.report, /To resume/)
})

test('run= that holds no craft run is refused with why; one that is no absolute path is refused before anything runs', async () => {
  const refused = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: '/tmp/not-a-run' },
    script: { 'step:resume': { exitCode: 1, stdout: '', stderr: 'craft: reading the run state /tmp/not-a-run/state.json' } },
  })
  assert.match(refused.report, /INCOMPLETE — review stopped: run="\/tmp\/not-a-run" cannot be resumed: reading the run state \/tmp\/not-a-run\/state\.json\./)
  assert.doesNotMatch(refused.report, /The run is in|To resume it|craft:review run=/, 'a refused directory is offered no resume')
  // Cut off, not refused: a timeout or a signal is reported as itself, and the resume stays offered.
  for (const code of [124, 137, 143]) {
    const cut = await runEngine('review', {
      args: { craftBin: '/opt/craft', run: RUN },
      script: { 'step:resume': { exitCode: code, stdout: '', stderr: '' } },
    })
    assert.doesNotMatch(cut.report, /cannot be resumed/, String(code))
    assert.ok(cut.report.includes(`the command exited ${code}`), cut.report)
    assert.ok(cut.report.includes(hint()), cut.report)
  }
  const relative = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: 'runs/x' },
    script: { 'log-run': { ok: true, output: ['wrote /store/r.json'] } },
  })
  assert.match(relative.report, /run="runs\/x" is not an absolute path/)
  assert.deepEqual(
    relative.calls.map(c => c.label),
    ['log-run'],
  )
})
