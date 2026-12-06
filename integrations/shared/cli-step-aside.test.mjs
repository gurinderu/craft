// A round whose submit another process held the run from (integrations/shared/cli-step-busy.mjs): its observations, handed
// out once, are set aside in the run by `craft <kind> note --aside`, which takes no lock, for the next step that takes
// the run's answers — so a resume still says the round ran weaker than asked; a step that could not set them aside says
// so in the busy answer. Every kind's Claude Code driver.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { runEngine, withPlan } from './engine-harness.mjs'

/** @type {{ exit: number, printed: { busy: { run: string, why: string } } }} */
const PARITY = JSON.parse(readFileSync(new URL('../../content/parity/busy-refusal.json', import.meta.url), 'utf8'))

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-aside-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

/** @param {unknown} value @param {number} [exitCode] */
const ran = (value, exitCode = 0) => ({ exitCode, stderr: '', stdout: typeof value === 'string' ? value : JSON.stringify(value) })
const RESOLVED = ran('root=/p/craft\nbin=/b/craft\n')
/** The busy line, as the binary prints it. */
const busy = () => ran({ busy: { ...PARITY.printed.busy, run: RUN } }, PARITY.exit)
/** @typedef {{ label: string, prompt: string, opts: { agentType?: string } }} ScriptCall */
/** A task naming `craft:rust-reviewer`, as the binary prints it. @param {string} id @param {string} kind */
const task = (id, kind) =>
  withPlan({
    id,
    label: `${kind}:${id}`,
    model: 'sonnet',
    kind,
    agentType: 'rust-reviewer',
    promptFile: `${RUN}/tasks/${id}.md`,
    schemaFile: `${RUN}/tasks/${id}.schema.json`,
    answerFile: `${RUN}/answers/${id}.json`,
  })
/** A typed task agent that fails on its agent and answers on the default type. @param {ScriptCall} c */
const fallsBack = c => {
  if (c.opts.agentType) return null
  const file = /to (\/\S+\.json) \(create/.exec(c.prompt)?.[1]
  mkdirSync(dirname(String(file)), { recursive: true })
  writeFileSync(String(file), '{}')
  return 'done'
}
/** The command a service step's prompt asks run. @param {string} prompt */
const commandOf = prompt => /\n\n(.+)\n\nReturn \{exitCode/s.exec(prompt)?.[1] ?? ''
/** The observations a command carries. @param {string} cmd @returns {{ round: number, tasks: Record<string, unknown>[] } | null} */
const observedIn = cmd => {
  const quoted = / --observed '((?:[^']|'\\'')*)'/.exec(cmd)?.[1]
  return quoted === undefined ? null : JSON.parse(quoted.replaceAll("'\\''", "'"))
}

/** Each kind: the engine, its arguments and script up to its first round, its round's task, and its binary. */
const KINDS = /** @type {const} */ ([
  ['review', 'review', { craftBin: '/opt/craft' }, {}, () => task('a', 'lens'), '/opt/craft'],
  [
    'triage',
    'triage-findings',
    { report: '/r/report.md', repo: '/work/repo' },
    { 'step:resolve': RESOLVED },
    () => task('gather-report', 'gatherReport'),
    '/b/craft',
  ],
  ['audit', 'audit', {}, { 'step:resolve': RESOLVED }, () => task('lens-1-rust-errors-0', 'lens'), '/b/craft'],
])

/**
 * The engine driven to a busy submit of a round whose task fell back, its aside step answered by `aside`.
 * @param {string} engine @param {object} args @param {object} script @param {object} t @param {unknown} aside
 * @param {(c: ScriptCall) => unknown} [agent]  the task's agent
 */
const busyRound = (engine, args, script, t, aside, agent = fallsBack) => {
  const label = /** @type {{ label: string }} */ (t).label
  const start = { run: RUN, done: false, phase: 'lens', pass: 1, repo: '/work/repo', tasks: [t] }
  return runEngine(engine, {
    args,
    script: {
      ...script,
      'step:start': ran(start),
      [label]: agent,
      'step:note': ran({ run: RUN, kept: [] }),
      'step:submit:1': busy(),
      'step:aside': aside,
    },
  })
}

for (const [kind, engine, args, script, t, bin] of KINDS)
  test(`${kind}: a round whose submit was busy sets its observations aside for the resume, and says so`, async () => {
    const run = await busyRound(engine, args, script, t(), ran({ run: RUN, aside: [`${RUN}/host-observed.aside-1.json`] }))
    const labels = run.calls.map(c => c.label)
    for (const never of ['step:recover', 'step:unfinished']) assert.ok(!labels.includes(never), labels.join(', '))
    const submit = commandOf(String(run.calls.find(c => c.label === 'step:submit:1')?.prompt))
    const aside = commandOf(String(run.calls.find(c => c.label === 'step:aside')?.prompt))
    assert.ok(aside.startsWith(`${bin} ${kind} note --aside --run '${RUN}' --observed '`), aside)
    assert.deepEqual(observedIn(aside), observedIn(submit), 'the observations the submit carried')
    assert.equal(observedIn(aside)?.tasks.filter(o => o['on'] === 'default').length, 1)
    assert.ok(run.report.includes("This round's observations were set aside in the run for its resume."), run.report)
  })

test("an aside step whose output is not the binary's {run, aside} is said as not set aside", async () => {
  const [, engine, args, script, t] = KINDS[2]
  for (const [stdout, said] of [
    [JSON.stringify({ run: RUN, kept: [] }), `its answer was not the binary's {run, aside}: ${JSON.stringify(JSON.stringify({ run: RUN, kept: [] }))}`],
    [JSON.stringify({ run: RUN, aside: [1] }), "its answer was not the binary's {run, aside}"],
    ['not json', "its answer was not the binary's {run, aside}"],
  ]) {
    const run = await busyRound(engine, args, script, t(), { exitCode: 0, stderr: '', stdout })
    assert.ok(run.report.includes(`This round's observations could not be set aside in the run (${said}`), run.report)
    assert.ok(!run.report.includes('were set aside'), run.report)
  }
})

test('an aside step that failed is said in the busy answer, its why with it', async () => {
  const [, engine, args, script, t] = KINDS[1]
  const failed = { exitCode: 1, stdout: '', stderr: 'craft: the run in /x is done: no note was kept\n' }
  const run = await busyRound(engine, args, script, t(), failed)
  assert.ok(
    run.report.includes(
      "This round's observations could not be set aside in the run (craft: the run in /x is done: no note was kept): its resume will not say how this round ran weaker than asked.",
    ),
    run.report,
  )
})

test('a round whose submit was busy and that observed nothing sets nothing aside', async () => {
  const [, engine, args, script, t] = KINDS[0]
  const answers = (/** @type {ScriptCall} */ c) => fallsBack({ ...c, opts: {} })
  const run = await busyRound(engine, args, script, t(), ran({}), answers)
  assert.ok(!run.calls.some(c => c.label === 'step:aside'), run.calls.map(c => c.label).join(', '))
  assert.ok(!run.report.includes("This round's observations"), run.report)
})
