// The triage engine (integrations/claude-code/src/triage-findings.js, integrations/shared/cli-triage-steps.mjs) driven end to
// end with scripted agents: the service agent's command output stands in for the `craft` binary, each scripted task
// agent writes its answer file as a real one would. What is pinned is the driver's loop — the binary got, the start
// with the engine's arguments, the step's tasks told where their files are, submit, done — and its answer: where the
// plan is, never the plan copied, as the binary words it; a stop and how to resume; a lost step read back from the
// binary's status; a run the binary never finished filed INCOMPLETE, and one it finished or stopped not filed by the
// driver (realm @nick/craft, nodes #616, #562). What the binary words is held to the answer this driver once worded by
// content/parity/triage-answer-cases.json (cli/crates/craft-triage/src/step/answer.rs).
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { askedRecover, binaryRefusal, engineArgsOf, filedUnfinished, runEngine, withPlan } from './engine-harness.mjs'
import { VERSION } from './audit-engine-script.mjs'

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-triage-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

/** A task as the binary prints it. @param {string} id @param {string} label @param {string} model @param {string} kind */
const task = (id, label, model, kind) =>
  withPlan({
    id,
    label,
    model,
    kind,
    promptFile: `${RUN}/tasks/${id}.md`,
    schemaFile: `${RUN}/tasks/${id}.schema.json`,
    answerFile: `${RUN}/answers/${id}.json`,
  })
/** A service agent's answer carrying `value` as stdout. @param {unknown} value @param {number} [exitCode] @param {string} [stderr] */
const ran = (value, exitCode = 0, stderr = '') => ({ exitCode, stdout: typeof value === 'string' ? value : JSON.stringify(value), stderr })
const RESOLVED = ran('root=/p/craft\nbin=/b/craft\n')
const pending = (/** @type {object[]} */ tasks) => ran({ run: RUN, done: false, phase: 'gather', tasks })
const PLAN_FILE = () => `${RUN}/plan.json`
/** The answer the binary words for a plan, as content/parity/triage-answer-cases.json holds it. */
const PLAN_ANSWER = () =>
  `## Triage\n\nThe plan is ${PLAN_FILE()} — read that file for the plan (\`plan_markdown\`), the triage ledger (\`ledger\`) and the issues to file (\`issues\`) (run ${RUN}).\n\nTwo accepted, one deferred.`
/** The answer the binary words for a run it holds stopped on the usage limit. @param {string} run */
const STOP_ANSWER = run =>
  `## Triage\n\n⚠️ INCOMPLETE — stopped: usage limit reached (weekly limit). The run is in ${run}. To resume it once agents can answer again: the Workflow \`craft:triage-findings run=${run}\` alone.\n\nNo run record is filed until the resumed run finishes.`
const done = (/** @type {Record<string, unknown>} */ more = {}) =>
  ran({
    run: RUN,
    done: true,
    planFile: PLAN_FILE(),
    recordFile: `${RUN}/record.json`,
    summary: 'Two accepted, one deferred.',
    filing: { runDir: '', rejoin: false, lost: [], record: 'filed' },
    answer: PLAN_ANSWER(),
    ...more,
  })
/** A task agent that writes `answer` to the answer file its prompt names. @param {unknown} answer */
const writes =
  answer =>
  (/** @type {{ prompt: string }} */ { prompt }) => {
    const file = /to (\/\S+\.json) \(create/.exec(prompt)?.[1]
    assert.ok(file, prompt)
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, JSON.stringify(answer))
    return 'done'
  }
/** The command a service step was asked to run. @param {{ calls: { label: string, prompt: string }[] }} run @param {string} label */
const command = (run, label) => {
  const c = run.calls.find(x => x.label === label)
  assert.ok(c, `no ${label}: ${run.calls.map(x => x.label).join(', ')}`)
  return /\n\n(.+)\n\nReturn \{exitCode/s.exec(c.prompt)?.[1] ?? ''
}
/** The command a service step was asked to run, the engine's arguments it hands the binary aside. @param {{ calls: { label: string, prompt: string }[] }} run @param {string} label */
const issued = (run, label) =>
  command(run, label)
    .split('\n')[0]
    ?.replace(/ --engine-args - <<'CRAFT_ENGINE_ARGS'$/, '') ?? ''
const logged = (/** @type {{ calls: { label: string }[] }} */ run) => run.calls.filter(c => c.label === 'step:unfinished')
/** What `craft triage unfinished` printed when its record landed. */
const FILED = { exitCode: 0, stdout: JSON.stringify({ filed: true, file: '/store/r.json', lost: [] }), stderr: '' }

/** `craft triage recover`'s printed ending (cli/bin/craft/src/recover.rs), whose decisions its own tests hold. @param {Record<string, unknown>} ending */
const recovers = ending => ran({ run: RUN, ...ending })
/** The run the binary ended, its step `done(more)` prints. @param {Record<string, unknown>} [more] */
const ended = (more = {}) => recovers({ ending: 'finished', step: JSON.parse(done(more).stdout) })
/** A run the binary did not end, standing at `phase` and filed by the binary as `filed` says. @param {string} phase @param {Record<string, unknown>} [more] */
const standing = (phase, more = {}) =>
  recovers({ ending: 'stopped', cause: 'step', standing: '', phase, gateCut: false, filed: { filed: true, lost: [] }, ...more })

const GATHER = () => task('gather-report', 'gather:report', 'sonnet', 'gatherReport')
const PLAN = () => task('plan', 'plan', 'opus', 'plan')

test('a run gets the binary, starts with the engine’s arguments, runs each step’s tasks and names the plan file', async () => {
  const args = {
    report: '/r/report.md',
    base: 'abc123',
    prBase: 'def456',
    repo: '/work/repo',
    priorLedger: [{ stable_id: 'x', verdict: 'reject', reason: 'r' }],
  }
  const run = await runEngine('triage-findings', {
    args,
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending([GATHER()]),
      'gather:report': writes({ source: 'review', findings: [] }),
      'step:submit:1': pending([PLAN()]),
      plan: writes({ plan_markdown: 'BODY', summary: 'S', ledger: [] }),
      'step:submit:2': done(),
    },
  })
  // Whole, so a flag the shared driver hands other kinds (the audit's `--craft-root`) cannot reach the triage unseen.
  assert.equal(issued(run, 'step:start'), `/b/craft triage start --record '${VERSION}' --record-root '/p/craft'`)
  assert.deepEqual(engineArgsOf(run, 'step:start'), args, 'the arguments whole, for the binary to judge and take')
  assert.equal(command(run, 'step:submit:2'), `/b/craft triage submit --run '${RUN}'`)
  assert.equal(run.calls.find(c => c.label === 'plan')?.opts.model, 'opus', 'the task runs on the model the binary named')
  assert.equal(run.report, PLAN_ANSWER(), 'the binary’s answer, as it is')
  assert.ok(!run.report.includes('BODY'), 'the plan is read from its file, never copied into the answer')
  assert.deepEqual(logged(run), [], 'the binary files a finished run’s record itself')
})

for (const [name, args, script, root] of /** @type {[string, Record<string, unknown>, Record<string, unknown>, string][]} */ ([
  ['with its plugin root, checked', { craftRoot: '/r/craft' }, { 'step:root': ran('root=/r/craft\n') }, '/r/craft'],
  ['alone, the record’s root located', {}, { 'step:locate': ran('root=/l/craft\n') }, '/l/craft'],
]))
  test(`a local build ${name} starts with the record’s root and nothing else`, async () => {
    const run = await runEngine('triage-findings', { args: { report: '/r.md', craftBin: '/b/craft', ...args }, script: { ...script, 'step:start': done() } })
    assert.equal(issued(run, 'step:start'), `/b/craft triage start --record '${VERSION}' --record-root '${root}'`)
  })

test('run= resumes the run with the binary’s submit --resume, never a start', async () => {
  const run = await runEngine('triage-findings', { args: { run: '/r/run-1', repo: '/work/repo' }, script: { 'step:resolve': RESOLVED, 'step:resume': done() } })
  assert.equal(issued(run, 'step:resume'), "/b/craft triage submit --run '/r/run-1' --resume")
  assert.deepEqual(engineArgsOf(run, 'step:resume'), { run: '/r/run-1', repo: '/work/repo' })
  assert.ok(!run.calls.some(c => c.label === 'step:start'))
  assert.match(run.report, /^## Triage\n\nThe plan is /)
})

test('a run the binary stopped on the usage limit says how to resume it and is filed by no one here', async () => {
  const stopped = ran({
    run: RUN,
    done: true,
    phase: 'validate',
    stopped: { cause: 'limit', text: 'weekly limit' },
    line: 'stopped: usage limit reached (weekly limit)',
    resume: 'r',
    answer: STOP_ANSWER(RUN),
  })
  const run = await runEngine('triage-findings', { args: { report: '/r.md' }, script: { 'step:resolve': RESOLVED, 'step:start': stopped } })
  assert.match(run.report, /^## Triage\n\n⚠️ INCOMPLETE — stopped: usage limit reached \(weekly limit\)\. The run is in /)
  assert.ok(run.report.includes(`craft:triage-findings run=${RUN}`), run.report)
  assert.deepEqual(logged(run), [])
})

test('a plan that failed is said in the binary’s words', async () => {
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': done({
        summary: undefined,
        failed: 'Triage failed: the Plan-phase agent returned no result.',
        answer: `## Triage\n\nTriage failed: the Plan-phase agent returned no result.\n\nThe plan file ${PLAN_FILE()} holds the same (run ${RUN}).`,
      }),
    },
  })
  assert.match(run.report, /^## Triage\n\nTriage failed: the Plan-phase agent returned no result\.\n\nThe plan file .+plan\.json holds the same/)
})

test('a lost submit is recovered by the binary: a run it ended ends as it says', async () => {
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: { 'step:resolve': RESOLVED, 'step:start': pending([PLAN()]), plan: writes({}), 'step:submit:1': null, 'step:recover': ended() },
  })
  assert.match(command(run, 'step:recover'), new RegExp(`^/b/craft triage recover --run '${RUN}' --output-tokens \\d+$`))
  assert.match(run.report, /^## Triage\n\nThe plan is /)
  assert.deepEqual(logged(run), [])
})

test('a lost submit of a run still going stops it INCOMPLETE where the binary says, filed by the binary', async () => {
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending([PLAN()]),
      plan: writes({}),
      'step:submit:1': null,
      'step:recover': standing('validate', { filed: { filed: false, lost: ['the run record — disk full'] } }),
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /^## Triage\n\n⚠️ INCOMPLETE — triage stopped \(the binary reports the validate phase\): /)
  assert.deepEqual(logged(run), [], 'the binary filed it')
  assert.match(run.report, /Telemetry lost[\s\S]*the run record — disk full/, 'what its filing lost is said')
})

test("every refusal the binary printed of the engine's arguments is the answer, filed with the first one's class", async () => {
  const unknown = 'triage-findings cannot honour `depth`: not an argument it takes (it takes …). Nothing ran — re-launch without it.'
  const repo = 'repo="rel" refused: repo= must be an absolute path. Nothing ran — …'
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md', depth: 'light', repo: 'rel' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': binaryRefusal([
        [unknown, 'an argument the engine does not take was refused, nothing ran'],
        [repo, '`repo` argument refused — not a path an agent can `cd` to, nothing ran'],
      ]),
      'step:unfinished': FILED,
    },
  })
  assert.equal(run.report.split('\n\n')[0], `## Verdict\n⚠️ INCOMPLETE — ${unknown} ${repo}`)
  assert.equal(filedUnfinished(run)?.['refused'], 'an argument the engine does not take was refused, nothing ran')
  assert.ok(!run.calls.some(c => c.label.startsWith('gather')), 'no agent past the refusal')
})

test('arguments that did not reach the binary whole stop the start as a lost step, never filed as a refused argument', async () => {
  const why =
    "the engine's arguments did not reach the binary as one JSON object: they are not JSON (x). Nothing ran — their hand-off garbled them, not the caller: launch the run again."
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': binaryRefusal([[why, "the engine's arguments did not reach the binary whole, nothing ran"]]),
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /INCOMPLETE — triage stopped: the command exited 2: craft: the engine's arguments did not reach the binary/)
  const filed = filedUnfinished(run)
  assert.equal(filed?.['refused'], undefined)
  assert.equal(filed?.['lost'], 'start')
})

test('a command line clap refused at a start is a lost step, filed as one, never a refused argument', async () => {
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: { 'step:resolve': RESOLVED, 'step:start': ran('', 2, "error: unexpected argument '--engine-args' found\n"), 'step:unfinished': FILED },
  })
  assert.match(run.report, /INCOMPLETE — triage stopped: the craft binary is older than this engine: it does not know --engine-args/)
  const filed = filedUnfinished(run)
  assert.equal(filed?.['refused'], undefined)
  assert.equal(filed?.['lost'], 'start')
})

test('a binary too old for --engine-args on a resume is a lost step: recovered, the mismatch named, the resume offered', async () => {
  const clap = ran('', 2, "error: unexpected argument '--engine-args' found\n")
  const run = await runEngine('triage-findings', {
    args: { run: '/r/run-1' },
    script: { 'step:resolve': RESOLVED, 'step:resume': clap, 'step:recover': clap, 'step:unfinished': FILED },
  })
  assert.ok(
    run.calls.some(c => c.label === 'step:recover'),
    'the lost step is recovered, not refused',
  )
  assert.match(run.report, /the craft binary is older than this engine: it does not know --engine-args/)
  assert.ok(run.report.includes('craft:triage-findings run=/r/run-1'), run.report)
  assert.equal(filedUnfinished(run)?.['refused'], undefined)
})

test('an argument the binary refuses at the start is filed as a refusal, in the binary’s words', async () => {
  const run = await runEngine('triage-findings', {
    args: { base: 'x' },
    script: {
      'step:resolve': RESOLVED,
      // As the binary prints a value only its run judges to a driver (cli/bin/craft/src/engine_args.rs, `judged`).
      'step:start': binaryRefusal([
        ['triage: a triage needs a source: a report file and/or a pull request. Nothing ran.', 'an argument value triage cannot use was refused, nothing ran'],
      ]),
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /INCOMPLETE — triage: a triage needs a source: a report file and\/or a pull request\. Nothing ran\./)
  assert.equal(filedUnfinished(run)?.['refused'], 'an argument value triage cannot use was refused, nothing ran')
})

test('a finished step carrying no answer is a lost step, recovered, never worded by the driver', async () => {
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending([PLAN()]),
      plan: writes({}),
      'step:submit:1': done({ answer: undefined }),
      'step:recover': ended(),
      'step:unfinished': FILED,
    },
  })
  assert.ok(
    run.calls.some(c => c.label === 'step:recover'),
    'recovered',
  )
  assert.equal(run.report, PLAN_ANSWER(), 'the recovered step’s answer')
})

test('a resumed run with no repository named that stops is filed from its directory, which names its repository', async () => {
  const run = await runEngine('triage-findings', {
    args: { run: '/r/run-1' },
    script: { 'step:resolve': RESOLVED, 'step:resume': null, 'step:unfinished': FILED },
  })
  assert.match(run.report, /^## Triage\n\n⚠️ INCOMPLETE — triage stopped: .+\. The run is in \/r\/run-1\./)
  assert.equal(filedUnfinished(run)?.['run'], '/r/run-1')
})

test('a lost submit of a run the binary stopped on the limit ends stopped, filed by no one here', async () => {
  const status = recovers({
    ending: 'finished',
    step: { run: RUN, phase: 'validate', done: false, tasks: [], stopped: { cause: 'limit', text: 'weekly limit' }, answer: STOP_ANSWER(RUN) },
  })
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending([PLAN()]),
      plan: writes({}),
      'step:submit:1': null,
      'step:recover': status,
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /^## Triage\n\n⚠️ INCOMPLETE — stopped: usage limit reached \(weekly limit\)\. The run is in /)
  assert.deepEqual(logged(run), [], 'the binary files it when the resumed run finishes')
})

test('a resumed run has its record filed from the run directory, which the binary keys to its repository', async () => {
  const run = await runEngine('triage-findings', {
    args: { run: '/r/run-1' },
    script: {
      'step:resolve': RESOLVED,
      'step:resume': ran({ run: '/r/run-1', done: false, repo: '/work/named', tasks: [PLAN()] }),
      'step:submit:1': null,
      'step:recover': null,
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /INCOMPLETE/)
  const filed = filedUnfinished(run)
  assert.deepEqual([filed?.['run'], filed?.['cwd'], filed?.['lost']], ['/r/run-1', undefined, 'step'], 'a recovery not read: the lost step filed')
})

test('a resume the binary refuses beside its start options files the refusal apart from the run', async () => {
  const why =
    'triage-findings cannot honour `pr` beside run=: a resumed run keeps its start options. Drop them to resume it, or start a new run to change them. Nothing ran.'
  const run = await runEngine('triage-findings', {
    args: { run: '/r/run', pr: 7 },
    script: {
      'step:resolve': RESOLVED,
      'step:resume': binaryRefusal([[why, 'start options beside run= were refused, nothing ran']]),
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /beside run=/)
  const filed = filedUnfinished(run)
  assert.deepEqual([filed?.['refused'], filed?.['run']], ['start options beside run= were refused, nothing ran', undefined])
  assert.ok(!run.calls.some(c => c.label === 'step:status'), 'a refused resume is no lost step')
})

for (const [name, reply] of Object.entries({
  'already done': ran('', 1, 'craft: the triage is done'),
  'lost completion': null,
  'unreadable completion': ran('cut JSON'),
})) {
  test(`resume ${name} is recovered by the binary and returns the filed plan without a second record`, async () => {
    const run = await runEngine('triage-findings', {
      args: { run: RUN, repo: '/work/repo' },
      script: { 'step:resolve': RESOLVED, 'step:resume': reply, 'step:recover': ended(), 'step:unfinished': FILED },
    })
    assert.match(command(run, 'step:recover'), /triage recover --run/)
    assert.match(run.report, /^## Triage\n\nThe plan is /)
    assert.deepEqual(logged(run), [])
  })
}

test('a failed resume ends on a stop the binary holds, without driver filing', async () => {
  const run = await runEngine('triage-findings', {
    args: { run: RUN, repo: '/work/repo' },
    script: {
      'step:resolve': RESOLVED,
      'step:resume': null,
      'step:recover': recovers({
        ending: 'finished',
        step: { run: RUN, done: false, phase: 'validate', stopped: { cause: 'limit', text: 'weekly limit' }, answer: STOP_ANSWER(RUN) },
      }),
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /stopped: usage limit reached \(weekly limit\)/)
  assert.deepEqual(logged(run), [])
})

for (const resume of [false, true])
  test(`a lost ${resume ? 'resume' : 'submit'} keeps a limit first seen while recovering`, async () => {
    const run = await runEngine('triage-findings', {
      args: resume ? { run: RUN, repo: '/work/repo' } : { report: '/r/report.md' },
      script: {
        'step:resolve': RESOLVED,
        'step:start': pending([PLAN()]),
        plan: writes({ plan_markdown: 'BODY', summary: 'S', ledger: [] }),
        'step:submit:1': ran('cut JSON'),
        'step:resume': ran('cut JSON'),
        'step:recover': () => {
          throw new Error("You've hit your limit · resets 3am (Europe/Berlin)")
        },
        'step:unfinished': FILED,
      },
    })
    assert.match(run.report, /stopped: usage limit reached \(You've hit your limit/)
    assert.ok(run.report.includes(`craft:triage-findings run=${RUN}`), run.report)
    const filed = filedUnfinished(run)
    assert.deepEqual([filed?.['lost'], filed?.['limit']], ['step', "You've hit your limit · resets 3am (Europe/Berlin)"])
  })

test('a recovered triage plan takes precedence over the limit the driver saw, which the binary is told', async () => {
  const run = await runEngine('triage-findings', {
    args: { report: '/r/report.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending([PLAN()]),
      plan: () => {
        throw new Error("You've hit your limit")
      },
      'step:submit:1': ran('cut JSON'),
      'step:recover': ended(),
    },
  })
  assert.equal(askedRecover(run)?.['limit'], "You've hit your limit")
  assert.match(run.report, /^## Triage\n\nThe plan is /)
  assert.deepEqual(logged(run), [], 'no driver record over the binary’s plan')
})

test('a plan whose record the binary could not file again ends on the binary’s answer, which says so', async () => {
  const answer = `${PLAN_ANSWER()}\n\n## ⚠️ Telemetry lost\n- transient failure`
  const run = await runEngine('triage-findings', {
    args: { run: RUN, repo: '/work/repo' },
    script: { 'step:resolve': RESOLVED, 'step:resume': null, 'step:recover': ended({ filing: { record: 'failed', lost: ['transient failure'] }, answer }) },
  })
  assert.equal(run.report, answer)
  assert.deepEqual(logged(run), [])
})

for (const [name, recover, filed] of /** @type {const} */ ([
  ['stands where the binary says', standing('validate'), false],
  ['could not be read', ran('cut'), true],
])) {
  test(`a failed resume whose recovery ${name} stops honestly`, async () => {
    const run = await runEngine('triage-findings', {
      args: { run: '/r/run', repo: '/work/repo' },
      script: { 'step:resolve': RESOLVED, 'step:resume': null, 'step:recover': recover, 'step:unfinished': FILED },
    })
    assert.match(command(run, 'step:recover'), /triage recover --run '\/r\/run'/)
    assert.match(run.report, /INCOMPLETE — triage stopped/)
    assert.equal(logged(run).length, filed ? 1 : 0)
    if (filed) assert.deepEqual([filedUnfinished(run)?.['run'], filedUnfinished(run)?.['lost']], ['/r/run', 'step'])
  })
}

test('a start cut short during its gate stops on that, filed by the binary, and asks for a new run', async () => {
  const run = await runEngine('triage-findings', {
    args: { run: RUN, repo: '/work/repo' },
    script: { 'step:resolve': RESOLVED, 'step:resume': null, 'step:recover': standing('scout', { gateCut: true }) },
  })
  assert.match(run.report, /its start was cut short while the mechanical gate ran/)
  assert.deepEqual(logged(run), [])
})

for (const resume of [false, true])
  test(`a finished triage whose refile handed out work after a lost ${resume ? 'resume' : 'submit'} stops unrecorded and files nothing`, async () => {
    const run = await runEngine('triage-findings', {
      args: resume ? { run: RUN, repo: '/work/repo' } : { report: '/r/report.md' },
      script: {
        'step:resolve': RESOLVED,
        'step:start': pending([PLAN()]),
        plan: writes({}),
        'step:submit:1': ran('cut JSON'),
        'step:resume': ran('cut JSON'),
        'step:recover': ran({
          run: RUN,
          ending: 'unrecorded',
          verdict: '',
          report: '/r/plan.json',
          why: "filing the finished run's record again handed out new work instead, so the run is not finished",
        }),
        'step:unfinished': FILED,
      },
    })
    assert.match(
      run.report,
      /INCOMPLETE — triage stopped: the command printed no JSON: cut JSON; filing the finished run's record again handed out new work instead/,
    )
    assert.ok(run.report.includes(`craft:triage-findings run=${RUN}`), run.report)
    assert.doesNotMatch(run.report, /whether the binary finished the run is unknown/)
    assert.deepEqual(logged(run), [])
  })

/** @type {Array<[string, unknown, RegExp]>} */
const RECOVERY_FAILURES = [
  [
    'refused',
    ran('', 1, 'Permission for this action was denied. The command was not run.'),
    /the harness's permission check refused the command, not craft[\s\S]*\/permissions/,
  ],
  ['exited', ran('', 1, 'cannot read state'), /Status recovery failed:.*triage recover --run.*the command exited 1: cannot read state/],
  [
    'unknown',
    ran({ run: '/r', ending: 'unknown', cause: 'step', failure: 'reading the triage state: gone' }),
    /Status recovery failed: `[^`\n]* triage recover --run [^`\n]*`: reading the triage state: gone/,
  ],
]
for (const resume of [false, true])
  for (const [failed, recover, why] of RECOVERY_FAILURES)
    test(`a ${failed} triage recovery after a lost ${resume ? 'resume' : 'submit'} preserves both failures and files no guessed record`, async () => {
      const run = await runEngine('triage-findings', {
        args: resume ? { run: RUN, repo: '/work/repo' } : { report: '/r/report.md' },
        script: {
          'step:resolve': RESOLVED,
          'step:start': pending([PLAN()]),
          plan: writes({}),
          'step:submit:1': ran('cut JSON'),
          'step:resume': ran('cut JSON'),
          'step:recover': recover,
          'step:unfinished': FILED,
        },
      })
      assert.match(run.report, why)
      assert.match(run.report, /triage stopped: the command printed no JSON: cut JSON/)
      assert.ok(run.report.includes(`craft:triage-findings run=${RUN}`), run.report)
      assert.match(run.report, /No additional run record was filed by this driver: whether the binary finished the run is unknown/)
      assert.deepEqual(logged(run), [])
    })

for (const resume of [false, true])
  test(`a failed triage recovery after ${resume ? 'resume' : 'submit'} preserves the limit and files nothing`, async () => {
    const run = await runEngine('triage-findings', {
      args: resume ? { run: RUN, repo: '/work/repo' } : { report: '/r/report.md' },
      script: {
        'step:resolve': RESOLVED,
        'step:start': pending([PLAN()]),
        plan: writes({}),
        'step:submit:1': { limit: "You've hit your limit" },
        'step:resume': { limit: "You've hit your limit" },
        'step:recover': ran('', 1, 'cannot read state'),
        'step:unfinished': FILED,
      },
    })
    assert.match(run.report, /stopped: usage limit reached \(You've hit your limit\)/)
    assert.match(run.report, /Status recovery failed:.*the command exited 1: cannot read state/)
    assert.ok(run.report.includes(`/b/craft triage recover --run '${RUN}' --limit`), run.report)
    assert.match(run.report, /No additional run record was filed by this driver: whether the binary finished the run is unknown/)
    assert.deepEqual(logged(run), [])
  })
