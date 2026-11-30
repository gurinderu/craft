// What a launcher of the JS review meets in the review driver (integrations/shared/cli-review-steps.mjs, integrations/shared/cli-review-keys.mjs,
// integrations/shared/cli-review-verdict.mjs): the arguments it does not take refused with nothing run and nothing filed, the
// launch options passed on to the binary (`optional`, `_recalled`, `_via` as `--nested` and, for the record it files,
// `--via`),
// and an answer that names each finding and its stop.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { runEngine } from './engine-harness.mjs'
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

// The JS review's arguments the driver does not take, then values it cannot use.
/** @type {Array<[string, unknown, RegExp]>} */
const REFUSED = [
  ['languages', ['rust'], /review cannot honour `languages`: each changed file goes to its profile \(Rust, Nix, general\); narrow with path=\. Nothing ran\./],
  ['deadlineMs', 1000, /cannot honour `deadlineMs`/],
  ['unitBatches', false, /cannot honour `unitBatches`/],
  ['unitBatchBudget', 400, /cannot honour `unitBatchBudget`/],
  ['unitAgentCeiling', 9000, /cannot honour `unitAgentCeiling`/],
  ['costModel', {}, /cannot honour `costModel`/],
  ['files', ['a.rs'], /cannot honour `files`/],
  ['batch', 2, /cannot honour `batch`/],
  ['maxRetries', 1, /cannot honour `maxRetries`/],
  ['_memory', 'none', /cannot honour `_memory`/],
  ['_memoryParts', {}, /cannot honour `_memoryParts`/],
  ['_externals', [], /cannot honour `_externals`/],
  ['_knownExternals', [], /cannot honour `_knownExternals`/],
  ['intnet', 'typo', /review cannot honour `intnet`: not an argument it takes \(it takes repo, base, .*\)\. Nothing ran — re-launch without it\./],
  ['optional', 7, /review: optional=7 is not true, all or a list of lens names\. Nothing ran\./],
  ['_via', 'rust audit; rm', /review: _via=.* is not an engine name\. Nothing ran\./],
  ['_recalled', 'yes', /review: _recalled="yes" is not true or false\. Nothing ran\./],
  ['repo', 'work/repo', /review: repo="work\/repo" is not an absolute path\. Nothing ran\./],
]

test.each(REFUSED)('%s is refused with nothing run and nothing filed', async (key, value, why) => {
  const run = await runEngine('review', { args: { repo: '/work/repo', craftBin: '/opt/craft', [key]: value }, script: {} })
  assert.deepEqual(run.calls, [], 'no agent: not the binary, which files records, so none is filed')
  assert.match(run.report, why)
  assert.match(run.report, /^## Verdict\n\n⚠️ INCOMPLETE — review.*Nothing ran.*$/m)
  assert.match(run.report, /No run record was filed: the argument was refused before the craft binary was got\./)
})

test("optional, _recalled and _via reach the binary's start as --optional, --no-recall, --nested and --via; absent, none", async () => {
  /** @param {Record<string, unknown>} args */
  const start = async args => String((await runWith(args)).calls.find(c => c.label === 'step:start')?.prompt)
  assert.match(await start({ optional: 'rust-performance' }), /review start --cwd \. --optional 'rust-performance' --record '[^']+' --paged$/m)
  assert.match(
    await start({ optional: ['performance', 'api-boundary'], _recalled: true }),
    /--optional 'performance,api-boundary' --no-recall --record '[^']+' --paged$/m,
  )
  assert.match(await start({ optional: true, _via: 'parent-engine' }), /--optional 'all' --nested --record '[^']+' --via 'parent-engine' --paged$/m)
  const plain = await start({ optional: false, _recalled: false })
  assert.doesNotMatch(plain, /--optional|--no-recall|--nested|--via/)
})

test("_recallDegraded beside _recalled reaches the binary's start as one --recall-degraded= argument; otherwise it is refused", async () => {
  /** @param {Record<string, unknown>} args */
  const start = async args => String((await runWith(args)).calls.find(c => c.label === 'step:start')?.prompt)
  assert.match(
    await start({ _recalled: true, _recallDegraded: "-q refused: it's required" }),
    /--no-recall --recall-degraded='-q refused: it'\\''s required' --record '[^']+' --paged$/m,
  )
  assert.doesNotMatch(await start({ _recalled: true }), /--recall-degraded/)
  assert.match((await runWith({ _recallDegraded: 'x' })).report, /_recallDegraded is taken only beside _recalled=true/)
  for (const bad of ['a\nb', '   ', '', 7])
    assert.match((await runWith({ _recalled: true, _recallDegraded: bad })).report, /_recallDegraded=.* is not one non-blank line of text/)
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
