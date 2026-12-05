// A resume (`run=`) whose own output the driver could not read may still have finished the run and filed its record
// (integrations/shared/cli-review-steps.mjs, opening and afterLost): the binary's recovery (`craft review recover`) is
// asked before the driver files anything, as after a lost submit, and the driver acts on the ending it prints (realm
// @nick/craft, nodes #731, #736). How the binary decides each ending is held by cli/bin/craft/src/recover/tests/.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { askedRecover, filedUnfinished, runEngine } from './engine-harness.mjs'

const RUN = '/tmp/run-r'
const REFUSED = 'Permission for this action was denied. The command was not run.'

/** The recovery's printed ending. @param {Record<string, unknown>} ending */
const says = ending => ({ exitCode: 0, stderr: '', stdout: JSON.stringify({ run: RUN, ...ending }) })

const FINISHED = says({
  ending: 'finished',
  step: {
    run: RUN,
    done: true,
    report: `${RUN}/report.md`,
    verdict: 'Block',
    line: 'Block',
    head: 'abc1234',
    notRun: [],
    filing: { record: 'filed', lost: [] },
  },
})
/** @param {string} cause */
const STOPPED = cause => says({ ending: 'stopped', cause, standing: 'phase verify', phase: 'verify', gateCut: false, filed: { filed: true, lost: [] } })

/** @param {Record<string, unknown>} script */
const lostResume = script =>
  runEngine('review', {
    args: { craftBin: '/opt/craft', run: RUN, repo: '/work/repo' },
    script: {
      'step:locate': { exitCode: 0, stdout: 'root=/opt/plugin\n', stderr: '' },
      'step:resume': { exitCode: 0, stderr: '', stdout: 'Error: the output was cut' },
      'step:unfinished': { exitCode: 0, stdout: JSON.stringify({ filed: true, file: '/store/r.json', lost: [] }), stderr: '' },
      ...script,
    },
  })

/** @param {{ calls: Array<{ label: string }> }} run */
const labels = run => run.calls.map(c => c.label)

test('a lost resume whose run the binary ended ends as the binary left it, with no record of the driver’s', async () => {
  const run = await lostResume({ 'step:recover': FINISHED })
  assert.deepEqual(labels(run), ['step:locate', 'step:resume', 'step:recover'])
  assert.match(run.report, /^## Verdict\n\n⛔ Block/, run.report)
  const asked = askedRecover(run)
  assert.deepEqual(
    [asked?.['run'], asked?.['harness'], asked?.['limit'], asked?.['paged'], asked?.['output-tokens-scope']],
    [RUN, undefined, undefined, 'true', 'turn-delta'],
    'the resumed run itself, nothing seen beside the lost step, and the telemetry a re-file carries',
  )
})

test('a lost resume whose run the binary did not end stops where the binary says, filed there by the binary', async () => {
  const run = await lostResume({ 'step:recover': STOPPED('step') })
  assert.deepEqual(labels(run), ['step:locate', 'step:resume', 'step:recover'])
  assert.match(run.report, /review stopped \(the binary reports phase verify\): the command printed no JSON/, run.report)
  assert.ok(run.report.includes(`craft:review run=${RUN}`), run.report)
  assert.equal(filedUnfinished(run), null, 'the recovery filed the INCOMPLETE record itself')
})

for (const [failed, recover, why] of /** @type {Array<[string, unknown, RegExp]>} */ ([
  ['was refused', { exitCode: 1, stdout: '', stderr: REFUSED }, /the harness's permission check refused the command, not craft/],
  ['failed', { exitCode: 1, stdout: '', stderr: 'cannot read state' }, /Status recovery failed:.*review recover.*the command exited 1: cannot read state/],
  [
    'could not read the status',
    says({ ending: 'unknown', cause: 'step', failure: 'reading the run state: gone' }),
    /Status recovery failed: `[^`\n]* review recover --run '\/tmp\/run-r'[^`\n]*`: reading the run state: gone/,
  ],
]))
  test(`a lost resume whose recovery ${failed} leaves completion unknown and files nothing`, async () => {
    const run = await lostResume({ 'step:recover': recover })
    assert.ok(!labels(run).includes('step:unfinished'), String(labels(run)))
    assert.match(run.report, /whether the binary finished the run is unknown/)
    assert.match(run.report, /the command printed no JSON/, "the resume's own failure kept")
    assert.match(run.report, why)
  })

test('a resume the binary refused, or the harness never ran, asks no recovery and has the binary file the lost start', async () => {
  const binary = await lostResume({ 'step:resume': { exitCode: 1, stdout: '', stderr: 'craft: reading the run state /tmp/run-r/state.json' } })
  assert.match(binary.report, /cannot be resumed: reading the run state/)
  assert.deepEqual([filedUnfinished(binary)?.['lost'], filedUnfinished(binary)?.['harness']], ['start', undefined])
  const harness = await lostResume({ 'step:resume': { exitCode: 1, stdout: '', stderr: REFUSED } })
  assert.match(harness.report, /the harness's permission check refused the command, not craft/)
  assert.deepEqual([filedUnfinished(harness)?.['lost'], filedUnfinished(harness)?.['harness']], ['start', 'true'])
  for (const run of [binary, harness]) assert.ok(!labels(run).includes('step:recover'), String(labels(run)))
})

test('a start whose step was lost asks no recovery: no run of its own is known to resume', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', repo: '/work/repo' },
    script: {
      'step:locate': { exitCode: 0, stdout: 'root=/opt/plugin\n', stderr: '' },
      'step:start': { exitCode: 0, stderr: '', stdout: 'Error: the output was cut' },
      'step:unfinished': { exitCode: 0, stdout: JSON.stringify({ filed: true, file: '/store/r.json', lost: [] }), stderr: '' },
    },
  })
  assert.ok(!labels(run).includes('step:recover'), String(labels(run)))
  assert.match(run.report, /review stopped: the command printed no JSON/)
  assert.equal(filedUnfinished(run)?.['lost'], 'start')
})

/** A first page naming `named` whose next page step the harness refused. @param {string} named */
const pageRefused = named => {
  const step = JSON.stringify({ run: named, done: false, tasks: [] })
  return { exitCode: 0, stderr: '', stdout: `craft-out ${named} ${String(step.length)} 0 5\n${step.slice(0, 5)}\ncraft-page 5\n` }
}

test('a resume whose first page named its run but whose page step the harness refused still asks the recovery', async () => {
  const run = await lostResume({ 'step:resume': pageRefused(RUN), 'step:resume:page': { exitCode: 1, stdout: '', stderr: REFUSED }, 'step:recover': FINISHED })
  assert.equal(askedRecover(run)?.['harness'], 'true', 'the refusal said to the binary')
  assert.ok(!labels(run).includes('step:unfinished'), 'no second record beside the binary’s own')
  assert.match(run.report, /^## Verdict\n\n⛔ Block/, run.report)
})

/** A start whose first page named its run and whose next page was not read. @param {Record<string, unknown>} script */
const lostStartPage = script =>
  runEngine('review', {
    args: { craftBin: '/opt/craft', repo: '/work/repo' },
    script: {
      'step:locate': { exitCode: 0, stdout: 'root=/opt/plugin\n', stderr: '' },
      'step:start': pageRefused(RUN),
      'step:start:page': { exitCode: 1, stdout: '', stderr: REFUSED },
      ...script,
    },
  })

test('a start whose first page named its run but whose next page was not read has that run recovered', async () => {
  const run = await lostStartPage({ 'step:recover': FINISHED })
  assert.deepEqual([askedRecover(run)?.['run'], askedRecover(run)?.['harness']], [RUN, 'true'])
  assert.ok(!labels(run).includes('step:unfinished'), 'no second record beside the binary’s own')
  assert.match(run.report, /^## Verdict\n\n⛔ Block/, run.report)
})

test('a start whose named run the binary did not end is filed once, by the binary, and offers its resume', async () => {
  const run = await lostStartPage({ 'step:recover': STOPPED('harness') })
  assert.ok(!labels(run).includes('step:unfinished'), String(labels(run)))
  assert.ok(run.report.includes(`craft:review run=${RUN}`), run.report)
})

test('a start whose named run could not be recovered, its recovery refused, files nothing and says completion is unknown', async () => {
  const run = await lostStartPage({ 'step:recover': { exitCode: 1, stdout: '', stderr: REFUSED } })
  assert.ok(!labels(run).includes('step:unfinished'), String(labels(run)))
  assert.match(run.report, /whether the binary finished the run is unknown/)
})

test('a resume recovers the run it was given, whatever directory its unread first page named', async () => {
  const run = await lostResume({
    'step:resume': pageRefused('/tmp/run-other'),
    'step:resume:page': { exitCode: 1, stdout: '', stderr: REFUSED },
    'step:recover': STOPPED('harness'),
  })
  assert.equal(askedRecover(run)?.['run'], RUN, 'the run= given, not the name an unread page carried')
})

for (const [what, recover, brief] of /** @type {const} */ ([
  ['was cut', { exitCode: 0, stderr: '', stdout: 'cut' }, true],
  ['names no ending', says({ ending: 'what' }), false],
]))
  test(`a recovery whose output ${what} stops the run and has the binary file the lost step`, async () => {
    const run = await lostResume({ 'step:recover': recover })
    assert.equal(labels(run).includes('step:recover:brief'), brief, 'an output not read whole is asked again in brief')
    assert.deepEqual([filedUnfinished(run)?.['run'], filedUnfinished(run)?.['lost']], [RUN, 'step'])
    assert.match(run.report, /review stopped: the command printed no JSON/, run.report)
  })
