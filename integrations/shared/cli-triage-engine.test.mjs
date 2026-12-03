// The triage engine (integrations/claude-code/src/triage-findings.js, integrations/shared/cli-triage-steps.mjs) driven end to
// end with scripted agents: the service agent's command output stands in for the `craft` binary, each scripted task
// agent writes its answer file as a real one would. What is pinned is the driver's loop — the binary got, the start
// with the engine's arguments, the step's tasks told where their files are, submit, done — and its answer: where the
// plan is, never the plan copied; a stop and how to resume; a lost step read back from the binary's status; a run the
// binary never finished filed INCOMPLETE, and one it finished or stopped not filed by the driver (realm @nick/craft,
// node #616).
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { binaryRefusal, engineArgsOf, filedUnfinished, runEngine, withPlan } from './engine-harness.mjs'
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
const done = (/** @type {Record<string, unknown>} */ more = {}) =>
  ran({
    run: RUN,
    done: true,
    planFile: PLAN_FILE(),
    recordFile: `${RUN}/record.json`,
    summary: 'Two accepted, one deferred.',
    filing: { runDir: '', rejoin: false, lost: [], record: 'filed' },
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
  assert.match(run.report, new RegExp(`^## Triage\\n\\nThe plan is ${PLAN_FILE()} — read that file for the plan`))
  assert.ok(run.report.includes('Two accepted, one deferred.'), run.report)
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
  })
  const run = await runEngine('triage-findings', { args: { report: '/r.md' }, script: { 'step:resolve': RESOLVED, 'step:start': stopped } })
  assert.match(run.report, /^## Triage\n\n⚠️ INCOMPLETE — stopped: usage limit reached \(weekly limit\)\. The run is in /)
  assert.ok(run.report.includes(`craft:triage-findings run=${RUN}`), run.report)
  assert.deepEqual(logged(run), [])
})

test('a plan that failed is said in the binary’s words', async () => {
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: { 'step:resolve': RESOLVED, 'step:start': done({ summary: undefined, failed: 'Triage failed: the Plan-phase agent returned no result.' }) },
  })
  assert.match(run.report, /^## Triage\n\nTriage failed: the Plan-phase agent returned no result\.\n\nThe plan file .+plan\.json holds the same/)
})

test('a lost submit is read back from the status: a run the binary ended ends as it says', async () => {
  const status = ran({ run: RUN, phase: 'done', done: true, tasks: [], planFile: PLAN_FILE(), recordFile: `${RUN}/record.json`, summary: 'S' })
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: { 'step:resolve': RESOLVED, 'step:start': pending([PLAN()]), plan: writes({}), 'step:submit:1': null, 'step:status': status },
  })
  assert.match(run.report, /^## Triage\n\nThe plan is /)
  assert.deepEqual(logged(run), [])
})

test('a lost submit of a run still going stops it INCOMPLETE, filed with the stop’s lines', async () => {
  const status = ran({ run: RUN, phase: 'validate', done: false, tasks: [] })
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending([PLAN()]),
      plan: writes({}),
      'step:submit:1': null,
      'step:status': status,
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /^## Triage\n\n⚠️ INCOMPLETE — triage stopped \(the binary reports the validate phase\): /)
  const filed = filedUnfinished(run)
  assert.deepEqual([filed?.kind, filed?.['run'], filed?.['cause']], ['triage', RUN, 'step'])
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

test('an argument the binary refuses at the start is filed as a refusal, in the binary’s words', async () => {
  const run = await runEngine('triage-findings', {
    args: { base: 'x' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': ran('', 2, 'craft: a triage needs a source: a report file and/or a pull request'),
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /INCOMPLETE — triage: a triage needs a source: a report file and\/or a pull request\. Nothing ran\./)
  assert.equal(filedUnfinished(run)?.['refused'], 'an argument value triage cannot use was refused, nothing ran')
})

test('a write the binary could not land is said in the answer', async () => {
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': done({ filing: { runDir: '', rejoin: false, lost: ['the run record — the index lock stayed taken'], record: 'failed' } }),
    },
  })
  assert.match(run.report, /Telemetry lost[\s\S]*the run record — the index lock stayed taken/)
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
  const status = ran({ run: RUN, phase: 'validate', done: false, tasks: [], stopped: { cause: 'limit', text: 'weekly limit' } })
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending([PLAN()]),
      plan: writes({}),
      'step:submit:1': null,
      'step:status': status,
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /^## Triage\n\n⚠️ INCOMPLETE — stopped: usage limit reached \(weekly limit\)\. The run is in /)
  assert.deepEqual(logged(run), [], 'the binary files it when the resumed run finishes')
})

test('a lost submit of a finished run whose record did not land has it filed again, and ends as the re-file says', async () => {
  const status = ran({
    run: RUN,
    phase: 'done',
    done: true,
    tasks: [],
    planFile: PLAN_FILE(),
    recordFile: `${RUN}/record.json`,
    summary: 'S',
    filing: { runDir: '', rejoin: false, lost: ['x'], record: 'failed' },
  })
  const run = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending([PLAN()]),
      plan: writes({}),
      'step:submit:1': null,
      'step:status': status,
      'step:refile': done(),
    },
  })
  assert.match(command(run, 'step:refile'), /triage submit --run '.+' --resume/)
  assert.ok(!/Telemetry lost/.test(run.report), `the re-file landed: ${run.report}`)
})

test('a resumed run has its record filed from the run directory, which the binary keys to its repository', async () => {
  const run = await runEngine('triage-findings', {
    args: { run: '/r/run-1' },
    script: {
      'step:resolve': RESOLVED,
      'step:resume': ran({ run: '/r/run-1', done: false, repo: '/work/named', tasks: [PLAN()] }),
      'step:submit:1': null,
      'step:status': null,
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /INCOMPLETE/)
  const filed = filedUnfinished(run)
  assert.deepEqual([filed?.['run'], filed?.['cwd']], ['/r/run-1', undefined])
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
  test(`resume ${name} reads status and returns the filed plan without a second record`, async () => {
    const run = await runEngine('triage-findings', {
      args: { run: RUN, repo: '/work/repo' },
      script: { 'step:resolve': RESOLVED, 'step:resume': reply, 'step:status': done(), 'step:unfinished': FILED },
    })
    assert.match(command(run, 'step:status'), /triage status --run/)
    assert.match(run.report, /^## Triage\n\nThe plan is /)
    assert.deepEqual(logged(run), [])
    assert.ok(!run.calls.some(c => c.label === 'step:refile'), 'a filed record is not retried')
  })
}

test('a failed resume reads a limit-stopped status without driver filing', async () => {
  const run = await runEngine('triage-findings', {
    args: { run: RUN, repo: '/work/repo' },
    script: {
      'step:resolve': RESOLVED,
      'step:resume': null,
      'step:status': ran({ run: RUN, done: false, phase: 'validate', stopped: { cause: 'limit', text: 'weekly limit' } }),
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /stopped: usage limit reached \(weekly limit\)/)
  assert.deepEqual(logged(run), [])
  assert.ok(!run.calls.some(c => c.label === 'step:refile'))
})

for (const resume of [false, true])
  test(`a lost ${resume ? 'resume' : 'submit'} keeps a limit first seen while reading status`, async () => {
    const run = await runEngine('triage-findings', {
      args: resume ? { run: RUN, repo: '/work/repo' } : { report: '/r/report.md' },
      script: {
        'step:resolve': RESOLVED,
        'step:start': pending([PLAN()]),
        plan: writes({ plan_markdown: 'BODY', summary: 'S', ledger: [] }),
        'step:submit:1': ran('cut JSON'),
        'step:resume': ran('cut JSON'),
        'step:status': () => {
          throw new Error("You've hit your limit · resets 3am (Europe/Berlin)")
        },
        'step:unfinished': FILED,
      },
    })
    assert.match(run.report, /stopped: usage limit reached \(You've hit your limit/)
    assert.ok(run.report.includes(`craft:triage-findings run=${RUN}`), run.report)
    assert.equal(filedUnfinished(run)?.['cause'], 'limit')
  })

test('a recovered triage plan takes precedence over the limit the driver saw', async () => {
  const run = await runEngine('triage-findings', {
    args: { report: '/r/report.md' },
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending([PLAN()]),
      plan: () => {
        throw new Error("You've hit your limit")
      },
      'step:submit:1': ran('cut JSON'),
      'step:status': done(),
    },
  })
  assert.match(run.report, /^## Triage\n\nThe plan is /)
  assert.deepEqual(logged(run), [], 'no driver record over the binary’s plan')
})

for (const lands of [true, false])
  test(`a lost resume retries the failed filing; refile readable=${lands}`, async () => {
    const run = await runEngine('triage-findings', {
      args: { run: RUN, repo: '/work/repo' },
      script: {
        'step:resolve': RESOLVED,
        'step:resume': null,
        'step:status': done({ filing: { record: 'failed', lost: ['transient failure'] } }),
        'step:refile': lands ? done() : null,
        'step:unfinished': FILED,
      },
    })
    assert.equal(command(run, 'step:refile'), `/b/craft triage submit --run '${RUN}' --resume`)
    assert.match(run.report, /^## Triage\n\nThe plan is /)
    assert.equal(run.report.includes('Telemetry lost'), !lands)
    assert.deepEqual(logged(run), [])
  })

for (const [name, status] of Object.entries({
  pending: ran({ run: '/r/run', done: false, phase: 'validate', tasks: [] }),
  unreadable: ran('cut'),
})) {
  test(`a failed resume with ${name} status stops honestly after checking status`, async () => {
    const run = await runEngine('triage-findings', {
      args: { run: '/r/run', repo: '/work/repo' },
      script: { 'step:resolve': RESOLVED, 'step:resume': null, 'step:status': status, 'step:unfinished': FILED },
    })
    assert.match(command(run, 'step:status'), /triage status --run/)
    assert.match(run.report, /INCOMPLETE — triage stopped/)
    assert.equal(logged(run).length, 1)
    assert.deepEqual([filedUnfinished(run)?.['run'], filedUnfinished(run)?.['cause']], ['/r/run', 'step'])
    assert.ok(!run.calls.some(c => c.label === 'step:refile'))
  })
}

for (const resume of [false, true])
  for (const refused of [false, true])
    test(`a ${refused ? 'refused' : 'failed'} triage status after a lost ${resume ? 'resume' : 'submit'} preserves both failures and files no guessed record`, async () => {
      const run = await runEngine('triage-findings', {
        args: resume ? { run: RUN, repo: '/work/repo' } : { report: '/r/report.md' },
        script: {
          'step:resolve': RESOLVED,
          'step:start': pending([PLAN()]),
          plan: writes({}),
          'step:submit:1': ran('cut JSON'),
          'step:resume': ran('cut JSON'),
          'step:status': ran('', 1, refused ? 'Permission for this action was denied. The command was not run.' : 'cannot read state'),
          'step:unfinished': FILED,
        },
      })
      if (refused) assert.match(run.report, /the harness's permission check refused the command, not craft/)
      else assert.match(run.report, /Status recovery failed:.*the command exited 1: cannot read state/)
      assert.match(run.report, /triage stopped: the command printed no JSON: cut JSON/)
      assert.ok(run.report.includes(`/b/craft triage status --run '${RUN}'`), run.report)
      if (refused) assert.match(run.report, /\/permissions/)
      assert.ok(run.report.includes(`craft:triage-findings run=${RUN}`), run.report)
      assert.match(run.report, /whether the binary finished the run is unknown/)
      assert.match(run.report, /No additional run record was filed by this driver/)
      assert.deepEqual(logged(run), [])
    })

for (const resume of [false, true])
  test(`a failed triage status after ${resume ? 'resume' : 'submit'} preserves the limit and files nothing`, async () => {
    const run = await runEngine('triage-findings', {
      args: resume ? { run: RUN, repo: '/work/repo' } : { report: '/r/report.md' },
      script: {
        'step:resolve': RESOLVED,
        'step:start': pending([PLAN()]),
        plan: writes({}),
        'step:submit:1': { limit: "You've hit your limit" },
        'step:resume': { limit: "You've hit your limit" },
        'step:status': ran('', 1, 'cannot read state'),
        'step:unfinished': FILED,
      },
    })
    assert.match(run.report, /stopped: usage limit reached \(You've hit your limit\)/)
    assert.match(run.report, /Status recovery failed:.*the command exited 1: cannot read state/)
    assert.ok(run.report.includes(`/b/craft triage status --run '${RUN}'`), run.report)
    assert.match(run.report, /No additional run record was filed by this driver: whether the binary finished the run is unknown/)
    assert.deepEqual(logged(run), [])
  })

test('a known triage ending survives refused re-filing', async () => {
  const run = await runEngine('triage-findings', {
    args: { run: RUN, repo: '/work/repo' },
    script: {
      'step:resolve': RESOLVED,
      'step:resume': null,
      'step:status': done({ filing: { record: 'failed', lost: ['record write failed'] } }),
      'step:refile': ran('', 1, 'Permission for this action was denied. The command was not run.'),
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /^## Triage\n\nThe plan is /)
  assert.match(run.report, /record write failed/)
  assert.doesNotMatch(run.report, /whether the binary finished the run is unknown/)
  assert.deepEqual(logged(run), [])
})
