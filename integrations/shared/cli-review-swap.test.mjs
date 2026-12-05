// What a launcher of the JS review meets in the review driver (integrations/shared/cli-review-steps.mjs,
// integrations/shared/cli-review-verdict.mjs): its arguments handed to the binary whole, which judges them
// (cli/crates/craft-step/src/claude/args/review.rs; realm @nick/craft, node #562) — its refusal the answer, filed apart
// from any run —, and an answer that names each finding and its stop.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { binaryRefusal, engineArgsOf, filedUnfinished, runEngine } from './engine-harness.mjs'
import { usageLimitText } from './usage-limit.mjs'
import { finishedAnswer } from './cli-review-verdict.mjs'

/** The first line under an answer's `## Verdict` heading, null when it has none. @param {unknown} report */
const verdictLine = report => /^## Verdict[ \t]*\n+[ \t]*(\S.*)$/m.exec(String(report ?? ''))?.[1]?.trim() ?? null
/** The limit an answer names in its stop line, '' when it names none. @param {string} report */
const limitInReport = report => usageLimitText(/stopped: usage limit reached \((.+?)\)(?=[.;:,]|\s|$)/m.exec(report)?.[1] ?? '')

const RUN = '/tmp/run-s'
const FINDINGS = [
  { severity: 'High', file: 'src/lib.rs', line: 3, title: 'f returns 1\nwhere 0 is claimed', ruleId: '', tier: 'confirmed' },
  { severity: 'Low', file: 'src/lib.rs', line: 0, title: 'naming', ruleId: '', tier: 'unverified' },
]
/** The binary's finished step, `over` laid on it. @param {Record<string, unknown>} [over] */
const finished = (over = {}) => ({
  exitCode: 0,
  stderr: '',
  stdout: JSON.stringify({
    run: RUN,
    done: true,
    report: `${RUN}/report.md`,
    verdict: 'Block',
    line: 'Block — 1 High',
    findings: FINDINGS,
    filing: { runDir: '', rejoin: false, lost: [], record: 'filed' },
    ...over,
  }),
})
/** A run with `args` whose binary is done at once. @param {Record<string, unknown>} args @param {Record<string, unknown>} [over] */
const runWith = (args, over) => runEngine('review', { args: { craftBin: '/opt/craft', ...args }, script: { 'step:start': finished(over) } })

test("the arguments reach the binary whole, as the object the Workflow gave, beside only the driver's own flags", async () => {
  const args = { craftBin: '/opt/craft', optional: ['performance'], _recalled: true, _recallDegraded: "-q: it's", _via: 'parent', languages: ['rust'] }
  const run = await runEngine('review', { args, script: { 'step:start': finished() } })
  assert.deepEqual(engineArgsOf(run, 'step:start'), args)
  const start = String(run.calls.find(c => c.label === 'step:start')?.prompt)
  assert.match(start, /^\/opt\/craft review start --record '[^']+' --paged --engine-args - <<'CRAFT_ENGINE_ARGS'$/m)
  assert.match(start, /the line between the heredoc's markers copied character for character/)
})

test("the binary's refusal is the answer in its words, filed apart from any run with its class", async () => {
  const why = 'review cannot honour `languages`: each changed file goes to its profile (Rust, Nix, general); narrow with path=. Nothing ran.'
  const cls = 'an argument the engine does not take was refused, nothing ran'
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', craftRoot: '/plugin', run: RUN, languages: ['rust'] },
    script: {
      'step:root': { exitCode: 0, stdout: 'root=/plugin\n', stderr: '' },
      'step:resume': binaryRefusal([[why, cls]]),
      'step:unfinished': { exitCode: 0, stdout: '{"filed":true,"lost":[]}', stderr: '' },
    },
  })
  assert.equal(verdictLine(run.report), `⚠️ INCOMPLETE — ${why}`)
  const filed = filedUnfinished(run)
  assert.equal(filed?.['refused'], cls)
  assert.equal(filed['run'], undefined, 'a refused resume never files into the run it named')
  assert.ok(!run.calls.some(c => /^step:(submit|status)/.test(c.label)), JSON.stringify(run.calls.map(c => c.label)))
})

test("the answer lists each finding from the binary's JSON under its Block", async () => {
  const run = await runWith({})
  assert.match(
    run.report,
    /\n\n## Findings\n\n- \[High\] src\/lib\.rs:3 — f returns 1 where 0 is claimed \(confirmed\)\n- \[Low\] src\/lib\.rs — naming \(unverified\)$/,
  )
  assert.match(String(verdictLine(run.report)), /Block/)
})

test('a run the binary held on the usage limit says the stop once, under a verdict that is not a clean one', async () => {
  const stopped = { cause: 'limit', text: 'You have hit your limit · resets 5pm' }
  // The binary's line names the stop already; the answer names it once.
  const said = await runWith(
    {},
    { verdict: 'Approve', line: `Approve (INCOMPLETE) — stopped: usage limit reached (${stopped.text}). Resume once the limit resets`, stopped, findings: [] },
  )
  assert.equal(said.report.split('stopped: usage limit reached').length, 2, said.report)
  // A line that does not, the answer adds it.
  const bare = finishedAnswer({
    run: RUN,
    report: `${RUN}/report.md`,
    verdict: 'Approve (INCOMPLETE)',
    line: '',
    degraded: false,
    stopped: true,
    stopNote: `stopped: usage limit reached (${stopped.text})`,
    findings: [],
  })
  for (const report of [said.report, bare]) {
    assert.equal(limitInReport(report), stopped.text)
    assert.match(String(verdictLine(report)), /^⚠️ Approve \(INCOMPLETE\)/)
  }
})

test('a service step stopped by the usage limit answers with the stop', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft' },
    script: {
      'step:start': () => {
        throw new Error('You have hit your limit · resets 5pm')
      },
    },
  })
  assert.equal(limitInReport(run.report), 'You have hit your limit · resets 5pm')
  assert.match(String(verdictLine(run.report)), /INCOMPLETE/)
})
