// The review driver publishing a finished run's findings after the fact (`run=` with `comment=true`,
// integrations/shared/cli-review-steps.mjs; realm @nick/craft, node #270): it runs the binary's `craft review comment` through the
// service agent, handed the engine's arguments, and answers with the run's verdict and what landed on the PR, files
// nothing itself when the binary refuses the run, which is said in its own words; the binary's refusal of the arguments
// (any start option beside run=, a pr= that is no number) is filed apart from the run.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { binaryRefusal, engineArgsOf, filedUnfinished, runEngine } from './engine-harness.mjs'

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-run-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

/** @param {unknown} value */
const ran = value => ({ exitCode: 0, stdout: JSON.stringify(value), stderr: '' })

const PUBLISHED = () => ({
  run: RUN,
  done: true,
  report: `${RUN}/report.md`,
  verdict: 'Block',
  line: 'Block — 1 High',
  findings: [{ severity: 'High', file: 'src/lib.rs', line: 1, title: 'f returns the wrong value', tier: 'confirmed' }],
  sorting: { defect: 1, doubtful: 1, inDiffJudged: true, findings: [] },
  prComments: { pr: 7, url: 'u', requested: 1, posted: 1, already: 0, failed: 0, noFile: 0, reason: 'PR #7 https://github.com/o/r/pull/7', error: '' },
  filing: { runDir: '', rejoin: false, lost: [], record: 'filed', refiledFile: '/store/r.json' },
})

test('run= with comment=true publishes the finished run through the binary and files nothing itself', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', craftRoot: '/plugin', run: RUN, comment: true },
    script: {
      'step:root': { exitCode: 0, stdout: 'root=/plugin\n', stderr: '' },
      'step:comment': ran(PUBLISHED()),
    },
  })
  const comment = run.calls.find(c => c.label === 'step:comment')
  assert.match(
    comment?.prompt ?? '',
    new RegExp(`^/opt/craft review comment --run '${RUN}' --record-root '/plugin' --paged --engine-args - <<'CRAFT_ENGINE_ARGS'$`, 'm'),
  )
  assert.match(run.report, /^## Verdict\n\n⛔ Block — 1 High/)
  assert.match(run.report, /PR comments: 1 of 1 defect\(s\) posted, 0 already on the PR — PR #7 https:\/\/github\.com\/o\/r\/pull\/7\./)
  assert.ok(
    run.report.includes(
      "Doubtful: 1 finding(s) held back from the PR — the report's Doubtful section lists them for the human to choose; post a chosen one only through `craft review post` (the craft:addressing-findings skill runs it).",
    ),
    run.report,
  )
  assert.match(run.report, /- \[High\] src\/lib\.rs:1 — f returns the wrong value \(confirmed\)/)
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:root', 'step:comment'],
    'no submit, no lens, no logger',
  )
})

test("a refusal is said in the binary's words, nothing posted and nothing filed", async () => {
  const why =
    "nothing was posted: the PR's head moved to bbbbbbbbbbbb since the reviewed head aaaaaaaaaaaa, and its new commits change the lines of 1 defect(s): `src/lib.rs:1` f returns the wrong value — review the PR's head again"
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN, comment: true },
    script: {
      'step:locate': { exitCode: 0, stdout: 'root=/plugin\n', stderr: '' },
      'step:comment': { exitCode: 1, stdout: '', stderr: `craft: ${why}\n` },
    },
  })
  assert.ok(
    run.report.startsWith(`## Verdict\n\n⚠️ Nothing was posted on the PR — run=${JSON.stringify(RUN)} cannot be published on its PR: ${why}`),
    run.report,
  )
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:locate', 'step:comment'],
    'no INCOMPLETE record of a run the binary finished',
  )
})

test('a write of the record that did not land is said with the answer', async () => {
  const step = { ...PUBLISHED(), filing: { runDir: '', rejoin: false, lost: ['the publication in the run record — record not readable'], record: 'filed' } }
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', craftRoot: '/plugin', run: RUN, comment: true },
    script: { 'step:root': { exitCode: 0, stdout: 'root=/plugin\n', stderr: '' }, 'step:comment': ran(step) },
  })
  assert.match(run.report, /the publication in the run record — record not readable/)
})

test('the arguments the binary refuses beside run= are the answer, filed apart from the run, nothing published', async () => {
  const why = 'review cannot honour `depth` beside run=: … Nothing ran.'
  const cls = 'an argument value review cannot use was refused, nothing ran'
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', craftRoot: '/plugin', run: RUN, comment: true, depth: 'light' },
    script: {
      'step:root': { exitCode: 0, stdout: 'root=/plugin\n', stderr: '' },
      'step:comment': binaryRefusal([[why, cls]]),
      'step:unfinished': ran({ filed: true, lost: [] }),
    },
  })
  assert.match(run.report, /^## Verdict\n\n⚠️ INCOMPLETE — review cannot honour `depth` beside run=/)
  assert.deepEqual([filedUnfinished(run)?.['refused'], filedUnfinished(run)?.['run']], [cls, undefined])
  assert.doesNotMatch(run.report, /whether anything was posted/)
})

test('a lost step or a dead service agent is no refusal: the outcome is said unknown, with how to check it', async () => {
  for (const got of [null, { exitCode: 124, stdout: '', stderr: 'timed out' }, { exitCode: 0, stdout: 'garbled', stderr: '' }]) {
    const run = await runEngine('review', {
      args: { craftBin: '/opt/craft', craftRoot: '/plugin', run: RUN, comment: true },
      script: { 'step:root': { exitCode: 0, stdout: 'root=/plugin\n', stderr: '' }, 'step:comment': got },
    })
    assert.doesNotMatch(run.report, /Nothing was posted/, JSON.stringify(got))
    assert.match(run.report, /whether anything was posted on the PR is unknown/)
    assert.ok(run.report.includes(`craft review status --run '${RUN}'`), run.report)
    assert.match(run.report, /craft-finding/)
    assert.ok(!run.calls.some(c => /log-run|submit|lens/.test(c.label)), 'nothing filed, no review run')
  }
})

test("pr= reaches the binary in the engine's arguments, for a publication and for a start alike", async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', craftRoot: '/plugin', run: RUN, comment: true, pr: 42 },
    script: { 'step:root': { exitCode: 0, stdout: 'root=/plugin\n', stderr: '' }, 'step:comment': ran(PUBLISHED()) },
  })
  assert.doesNotMatch(run.calls.find(c => c.label === 'step:comment')?.prompt ?? '', / --pr /)
  assert.equal(/** @type {{ pr?: unknown }} */ (engineArgsOf(run, 'step:comment'))?.pr, 42)
  const start = await runEngine('review', {
    args: { repo: '/work/repo', craftBin: '/opt/craft', craftRoot: '/plugin', pr: 1488 },
    script: { 'step:root': { exitCode: 0, stdout: 'root=/plugin\n', stderr: '' }, 'step:start': { exitCode: 1, stdout: '', stderr: 'craft: stop\n' } },
  })
  assert.equal(/** @type {{ pr?: unknown }} */ (engineArgsOf(start, 'step:start'))?.pr, 1488)
})

test('a stopped run given comment=true is told to resume first, then publish', async () => {
  const stopped = `the run in ${RUN} has not finished: resume it first (\`craft review submit --run <dir> --resume\`)`
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', craftRoot: '/plugin', run: RUN, comment: true },
    script: { 'step:root': { exitCode: 0, stdout: 'root=/plugin\n', stderr: '' }, 'step:comment': { exitCode: 1, stdout: '', stderr: `craft: ${stopped}\n` } },
  })
  assert.ok(
    run.report.includes(`resume it with the Workflow \`craft:review run=${RUN}\` alone, then publish its findings with \`run=${RUN} comment=true\``),
    run.report,
  )
})
