// A round's observations kept in the run as a weaker run arises (integrations/shared/cli-step-noted.mjs; realm
// @nick/craft, nodes #762, #841): the writer's order, the note step's command and what counts as landed, then each
// engine driven until the harness cuts it at the round's submit — the note step already ran, naming the kind's `note`
// command, before the substitute agent answered. What the observations mean is the binary's.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { runEngine, withPlan } from './engine-harness.mjs'
import { keptTasks, noteKeeper, noteStep, observedArg } from './cli-step-noted.mjs'

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-noted-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

test('the writer sends one step at a time, the latest asked for meanwhile, and never what the run holds', async () => {
  /** @type {string[]} */
  const steps = []
  /** @type {() => void} */
  let release = () => {}
  const keeper = noteKeeper(async observed => {
    steps.push(observed)
    if (steps.length === 1) await new Promise(r => (release = () => r(undefined)))
    return true
  })
  keeper.want('1')
  keeper.want('2')
  keeper.want('3')
  release()
  await keeper.drained()
  assert.deepEqual(steps, ['1', '3'])
  keeper.want('3')
  await keeper.drained()
  assert.equal(steps.length, 2, 'what the run holds is not sent again')
  keeper.submitted()
  keeper.want('3')
  await keeper.drained()
  assert.equal(steps.length, 3, 'a submit took what the run held')
})

test('a step that did not land is sent again when asked again', async () => {
  /** @type {string[]} */
  const steps = []
  const answers = [false, true]
  const keeper = noteKeeper(async observed => {
    steps.push(observed)
    return answers.shift() ?? false
  })
  keeper.want('a')
  await keeper.drained()
  keeper.want('a')
  await keeper.drained()
  keeper.want('a')
  await keeper.drained()
  assert.deepEqual(steps, ['a', 'a'])
})

test('once the run is stopped no note step is asked for, nor the ones asked for meanwhile', async () => {
  let calls = 0
  let stopped = false
  /** @type {() => void} */
  let release = () => {}
  const open = new Promise(r => (release = () => r(undefined)))
  const keeper = noteKeeper(
    async () => {
      calls++
      await open
      return true
    },
    () => stopped,
  )
  keeper.want('a')
  keeper.want('b')
  stopped = true
  release()
  await keeper.drained()
  keeper.want('c')
  await keeper.drained()
  assert.equal(calls, 1)
})

/** A `serve` answering `got`, its prompts kept in `sent`. @param {unknown} got @param {string[]} sent @returns {import('./cli-step-service.mjs').Serve} */
const serving = (got, sent) => async (_label, _title, prompt) => {
  sent.push(prompt)
  if (got instanceof Error) throw got
  return got
}

test('a note step that throws is a dead step: logged, nothing landed, and the submit is never held', async () => {
  /** @type {string[]} */
  const logs = []
  const keep = noteStep(serving(new Error('agent budget exhausted (spent 3 of 3)'), []), l => logs.push(l), 'review', '/b/craft', '/r')
  assert.equal(await keep('{}'), false)
  assert.match(String(logs[0]), /^⚠️ the round's observations could not be kept in the run \(its agent threw: agent budget exhausted/)
})

test('a note step lands when the binary answers its {run, kept}; an answer off that schema does not', async () => {
  /** @type {string[]} */
  const logs = []
  /** @type {string[]} */
  const sent = []
  const say = (/** @type {string} */ l) => logs.push(l)
  assert.equal(await noteStep(serving(ran({ run: '/r', kept: ['a'] }), sent), say, 'audit', '/b/craft', '/r')('{"round":1}'), true)
  assert.equal(commandOf(String(sent[0])), `/b/craft audit note --run '/r' --observed '{"round":1}'`)
  for (const off of [{ exitCode: 0, stdout: 'done', stderr: '' }, ran({ run: '/r', kept: 'a' }), ran({ run: '/r', kept: [1] })]) {
    logs.length = 0
    assert.equal(await noteStep(serving(off, []), say, 'audit', '/b/craft', '/r')('{}'), false, JSON.stringify(off))
    assert.match(String(logs[0]), /its answer was not the binary's \{run, kept\}/)
  }
  logs.length = 0
  assert.equal(await noteStep(serving({ exitCode: 1, stdout: '', stderr: 'craft: no run\n' }, []), say, 'audit', '/b/craft', '/r')('{}'), false)
  assert.match(String(logs[0]), /\(craft: no run\)/)
})

test('a note step the usage limit stopped is said as the limit, not as a death', async () => {
  /** @type {string[]} */
  const logs = []
  const keep = noteStep(serving({ limit: 'weekly limit' }, []), l => logs.push(l), 'triage', '/b/craft', '/r')
  assert.equal(await keep('{}'), false)
  assert.deepEqual(logs, [
    "⛔ usage limit reached (weekly limit) before the round's observations were kept in the run; the submit still carries them, but a Workflow cut before it loses them",
  ])
})

/** A task whose plan stands in for `their-own`, an agent this plugin does not ship. @param {string} id */
const unshipped = id =>
  withPlan({
    id,
    label: `lens:${id}`,
    model: 'sonnet',
    kind: 'lens',
    agentType: 'their-own',
    promptFile: '/t/p.md',
    schemaFile: '/t/s.json',
    answerFile: '/t/a.json',
  })
/** A sandbox whose agents answer done. @param {string[]} logs */
const quiet = logs => ({ args: {}, agent: async () => 'done', parallel: async () => [], phase() {}, log: (/** @type {string} */ l) => logs.push(l) })

test("the submit's wait for a note step is bounded: past it the round's observations go with the submit", async () => {
  /** @type {string[]} */
  const logs = []
  let asked = 0
  const tasks = keptTasks(
    quiet(logs),
    () => false,
    () => {
      asked++
      return new Promise(() => {})
    },
    { waitMs: 30 },
  )
  tasks.begin(1)
  await tasks.run(unshipped('a'))
  const observed = await Promise.race([
    tasks.observed(1),
    sleep(5000).then(() => {
      throw new Error('the submit waited on a note step that never answered')
    }),
  ])
  assert.equal(asked, 1)
  assert.deepEqual(JSON.parse(observed), { round: 1, tasks: [{ id: 'a', on: 'default', agent: 'their-own', got: 'answered' }] })
  assert.ok(
    logs.some(l => l.includes('round 1: a note step had not answered in 0s — the submit goes on')),
    logs.join('\n'),
  )
  assert.equal(await tasks.observed(2), '', 'the submit took them')
})

test('a run already stopped sends no note step for a task that ran weaker', async () => {
  let asked = 0
  const tasks = keptTasks(
    quiet([]),
    () => true,
    async () => {
      asked++
      return true
    },
  )
  tasks.begin(1)
  await tasks.run(unshipped('a'))
  assert.notEqual(await tasks.observed(1), '', 'the submit still says it')
  assert.equal(asked, 0)
})

/** A service agent's answer carrying `value` as stdout. @param {unknown} value */
const ran = value => ({ exitCode: 0, stdout: JSON.stringify(value), stderr: '' })
const RESOLVED = { exitCode: 0, stdout: 'root=/p/craft\nbin=/b/craft\n', stderr: '' }
/** @typedef {{ prompt: string, opts: { agentType?: string } }} ScriptCall */
/** A task naming `agentType`, as the binary prints it. @param {string} id @param {string} kind @param {string} [agentType] */
const task = (id, kind, agentType) =>
  withPlan({
    id,
    label: `${kind}:${id}`,
    model: 'sonnet',
    kind,
    ...(agentType ? { agentType } : {}),
    promptFile: `${RUN}/tasks/${id}.md`,
    schemaFile: `${RUN}/tasks/${id}.schema.json`,
    answerFile: `${RUN}/answers/${id}.json`,
  })
/** The command a service step's prompt asks run. @param {string} prompt */
const commandOf = prompt => /\n\n(.+)\n\nReturn \{exitCode/s.exec(prompt)?.[1] ?? ''
/** The observations a command carries, read back. @param {string} cmd @returns {{ round: number, tasks: Record<string, unknown>[] } | null} */
const observedIn = cmd => {
  const quoted = / --observed '((?:[^']|'\\'')*)'/.exec(cmd)?.[1]
  return quoted === undefined ? null : JSON.parse(quoted.replaceAll("'\\''", "'"))
}
/** The binary's answer to a note step. */
const landed = () => ran({ run: RUN, kept: [] })
/** @param {number} ms */
const sleep = ms => new Promise(r => setTimeout(r, ms))

/**
 * One round whose tasks fall back from `craft:rust-reviewer` to the default type, run until the harness cuts the
 * Workflow at the round's submit: the note steps' commands, whether the first came before a substitute answered, and
 * the round's submit command, never answered.
 * @param {string} engine @param {Record<string, unknown>} args @param {Record<string, unknown>} script @param {object[]} tasks
 */
async function cutAtSubmit(engine, args, script, tasks) {
  /** @type {string[]} */
  const notes = []
  /** @type {(v?: unknown) => void} */
  let noted = () => {}
  const first = new Promise(r => (noted = r))
  /** @type {(cmd: string) => void} */
  let reached = () => {}
  const submitted = new Promise(r => (reached = r))
  let beforeAnswer = true
  // The note steps still running when the submit went out: none, since the submit waits for them.
  let running = 0
  let runningAtSubmit = -1
  /** @param {ScriptCall} c */
  const agentOf = async c => {
    if (c.opts.agentType === 'craft:rust-reviewer') return null
    beforeAnswer &&= await Promise.race([first.then(() => true), sleep(2000).then(() => false)])
    const file = /to (\/\S+\.json) \(create/.exec(c.prompt)?.[1]
    assert.ok(file, c.prompt)
    mkdirSync(dirname(file), { recursive: true })
    writeFileSync(file, '{}')
    return 'done'
  }
  const ended = runEngine(engine, {
    args,
    script: {
      ...script,
      ...Object.fromEntries(tasks.map(t => [/** @type {{ label: string }} */ (t).label, agentOf])),
      'step:note': async (/** @type {ScriptCall} */ c) => {
        notes.push(commandOf(c.prompt))
        noted()
        running++
        await sleep(20)
        running--
        return landed()
      },
      'step:submit:1': (/** @type {ScriptCall} */ c) => {
        runningAtSubmit = running
        reached(commandOf(c.prompt))
        // The harness cuts the Workflow here: its submit never answers, and nothing after it runs.
        return new Promise(() => {})
      },
    },
  })
  // An engine that ends without reaching the submit fails the test with what it said.
  const over = ended.then(r => {
    throw new Error(`the engine ended before its submit:\n${r.report}\n${r.logs.join('\n')}\n${r.calls.map(c => c.label).join(', ')}`)
  })
  const submit = /** @type {string} */ (await Promise.race([submitted, over]))
  return { notes, beforeAnswer, submit, runningAtSubmit }
}

/** What every cut round pins. @param {Awaited<ReturnType<typeof cutAtSubmit>>} got @param {string} kind @param {string} bin */
function assertKeptBeforeTheCut(got, kind, bin) {
  assert.ok(got.beforeAnswer, 'the note step ran before the substitute agent answered')
  assert.equal(got.runningAtSubmit, 0, 'the submit waits for every note step')
  assert.ok(got.notes.length >= 1, JSON.stringify(got))
  for (const cmd of got.notes) assert.ok(cmd.startsWith(`${bin} ${kind} note --run '${RUN}' --observed '`), cmd)
  const first = observedIn(String(got.notes[0]))?.tasks ?? []
  const begun = first.find(t => t['on'] === 'default')
  assert.deepEqual(begun, { id: begun?.['id'], on: 'default', agent: 'craft:rust-reviewer' }, 'said as it began, no outcome yet')
  assert.deepEqual(
    first.find(t => t['on'] === 'named' && t['id'] === begun['id']),
    { id: begun['id'], on: 'named', agent: 'craft:rust-reviewer', got: 'empty' },
  )
  const submitted = observedIn(got.submit)
  assert.equal(submitted?.round, 1)
  assert.ok(
    submitted.tasks.every(t => t['got'] !== undefined),
    'the submit says how every run came back',
  )
}

test('review: a round cut at its submit has kept its observations in the run, each fallback sent as it began', async () => {
  const tasks = [task('a', 'lens', 'rust-reviewer'), task('b', 'lens', 'rust-reviewer')]
  const got = await cutAtSubmit('review', { craftBin: '/opt/craft' }, { 'step:start': ran({ run: RUN, tasks, done: false }) }, tasks)
  assertKeptBeforeTheCut(got, 'review', '/opt/craft')
  assert.equal(got.notes.length, 2, JSON.stringify(got.notes))
  assert.equal(observedIn(String(got.notes[1]))?.tasks.filter(t => t['on'] === 'default').length, 2, 'the second carries both')
  assert.equal(observedIn(got.submit)?.tasks.length, 4)
})

test('triage: a round cut at its submit has kept its observations in the run', async () => {
  const tasks = [task('gather-report', 'gatherReport', 'rust-reviewer')]
  const script = { 'step:resolve': RESOLVED, 'step:start': ran({ run: RUN, done: false, phase: 'gather', tasks }) }
  assertKeptBeforeTheCut(await cutAtSubmit('triage-findings', { report: '/r/report.md', repo: '/work/repo' }, script, tasks), 'triage', '/b/craft')
})

test('audit: a round cut at its submit has kept its observations in the run', async () => {
  const tasks = [task('lens-1-rust-errors-0', 'lens', 'rust-reviewer')]
  const script = { 'step:resolve': RESOLVED, 'step:start': ran({ run: RUN, done: false, phase: 'lens', pass: 1, repo: '/work/repo', tasks }) }
  assertKeptBeforeTheCut(await cutAtSubmit('audit', {}, script, tasks), 'audit', '/b/craft')
})

test('a note step that died is said, and the submit still carries its observations', async () => {
  const tasks = [task('a', 'lens', 'rust-reviewer')]
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft' },
    script: {
      'step:start': ran({ run: RUN, tasks, done: false }),
      'lens:a': fallsBack,
      'step:note': { exitCode: 1, stdout: '', stderr: 'craft: /x holds no run (no state.json): no note was kept\n' },
      'step:submit:1': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve' }),
    },
  })
  assert.ok(
    run.logs.some(l => l.includes("the round's observations could not be kept in the run (craft: /x holds no run")),
    run.logs.join('\n'),
  )
  const submit = commandOf(String(run.calls.find(c => c.label === 'step:submit:1')?.prompt))
  assert.equal(observedIn(submit)?.tasks.length, 2)
})

test('a round where only the lean task agent fell back runs no note step, and the submit still says it', async () => {
  const tasks = [task('a', 'lens')]
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft' },
    script: {
      'step:start': ran({ run: RUN, tasks, done: false }),
      'lens:a': (/** @type {ScriptCall} */ c) => {
        if (c.opts.agentType) throw new Error("agent type 'craft:review-task' not found")
        return fallsBack(c)
      },
      'step:submit:1': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve', hostLog: ['a line the binary asks logged'] }),
    },
  })
  assert.ok(
    run.calls.some(c => c.label === 'lens:a' && c.opts.agentType === undefined),
    'it fell back',
  )
  assert.ok(!run.calls.some(c => c.label === 'step:note'), run.calls.map(c => c.label).join(', '))
  const submit = commandOf(String(run.calls.find(c => c.label === 'step:submit:1')?.prompt))
  assert.equal(observedIn(submit)?.tasks[0]?.['agent'], 'craft:review-task')
  assert.ok(run.logs.includes('a line the binary asks logged'), run.logs.join('\n'))
})

test('a task whose plan stands in from the start keeps its observation as it is dispatched', async () => {
  const tasks = [task('a', 'lens', 'their-own-reviewer')]
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft' },
    script: {
      'step:start': ran({ run: RUN, tasks, done: false }),
      'step:note': landed,
      'step:submit:1': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve' }),
    },
  })
  const labels = run.calls.map(c => c.label)
  assert.ok(labels.indexOf('step:note') >= 0 && labels.indexOf('step:note') < labels.indexOf('step:submit:1'), labels.join(', '))
  const kept = observedIn(commandOf(String(run.calls.find(c => c.label === 'step:note')?.prompt)))
  assert.deepEqual(kept?.tasks, [{ id: 'a', on: 'default', agent: 'their-own-reviewer' }])
})

/** A typed task agent that fails on its agent and answers on the default type. @param {ScriptCall} c */
const fallsBack = c => {
  if (c.opts.agentType) return null
  const file = /to (\/\S+\.json) \(create/.exec(c.prompt)?.[1]
  mkdirSync(dirname(String(file)), { recursive: true })
  writeFileSync(String(file), '{}')
  return 'done'
}

for (const [engine, args, script, bin] of /** @type {const} */ ([
  ['review', { craftBin: '/opt/craft' }, {}, '/opt/craft'],
  ['audit', {}, { 'step:resolve': RESOLVED }, '/b/craft'],
]))
  test(`${engine}: a submit took the round's observations, so the next round's note carries only its own`, async () => {
    const step = (/** @type {string} */ id) =>
      ran({ run: RUN, done: false, phase: 'lens', pass: 1, repo: '/work/repo', tasks: [task(id, 'lens', 'rust-reviewer')] })
    const run = await runEngine(engine, {
      args,
      script: {
        ...script,
        'step:start': step('a'),
        'lens:a': fallsBack,
        'step:submit:1': step('b'),
        'lens:b': fallsBack,
        'step:note': landed,
        'step:submit:2': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve' }),
      },
    })
    const notes = run.calls.filter(c => c.label === 'step:note').map(c => commandOf(c.prompt))
    assert.equal(notes.length, 2, notes.join('\n'))
    assert.ok(
      notes.every(n => n.startsWith(`${bin} ${engine} note `)),
      notes.join('\n'),
    )
    const second = observedIn(String(notes[1]))
    assert.equal(second?.round, 2)
    assert.deepEqual(
      second.tasks.map(t => t['id']),
      ['b', 'b'],
    )
  })

/** A task whose plan's `agent` threw `said` and the default agent then answered in its place. @param {string} id @param {string} agent @param {string} said */
const fell = (id, agent, said) => [
  /** @type {const} */ ({ id, on: 'named', agent, got: 'threw', said }),
  /** @type {const} */ ({ id, on: 'default', agent, got: 'answered' }),
]

test("a round's observations carry a throw's words only where the binary reads them: an agent's first and last, and its first missing type", () => {
  const AGENT = 'craft:rust-reviewer'
  const MISSING = `Error: Agent type '${AGENT}' not found`
  const seen = [
    ...fell('a', AGENT, 'Error: overloaded'),
    ...fell('b', AGENT, 'Error: overloaded'),
    ...fell('c', AGENT, MISSING),
    ...fell('d', AGENT, MISSING),
    ...fell('e', AGENT, 'Error: rate limited'),
    ...fell('x', 'craft:nix-reviewer', 'Error: overloaded'),
  ]
  const arg = JSON.parse(observedArg(1, seen))
  /** @type {{ id: string, on: string, said?: string }[]} */
  const tasks = arg.tasks
  assert.deepEqual(
    tasks.filter(t => t.on === 'named').map(t => [t.id, t.said]),
    [
      ['a', 'Error: overloaded'],
      ['c', MISSING],
      ['e', 'Error: rate limited'],
      ['x', 'Error: overloaded'],
    ],
  )
  assert.deepEqual(
    tasks.filter(t => t.on === 'default').map(t => t.id),
    ['a', 'b', 'c', 'd', 'e', 'x'],
    'every run in an agent’s place is counted',
  )
})

test('the observations of 200 fallen tasks of one missing agent stay well under 32 KiB', () => {
  const AGENT = 'craft:rust-reviewer'
  const MISSING = `Error: Agent type '${AGENT}' not found. Available agents: ${'general-purpose, '.repeat(10)}`.slice(0, 200)
  // Lens task ids as the binary names them: `lens-<round>-<lens>-<n>`.
  const seen = Array.from({ length: 200 }, (_, i) => fell(`lens-1-rust-errors-${i}`, AGENT, MISSING)).flat()
  const arg = observedArg(1, seen)
  assert.ok(arg.length < 20 * 1024, `${arg.length} bytes`)
  assert.equal(arg.split(MISSING).length - 1, 2, "the missing type said by the agent's first and last only")
  assert.equal(JSON.parse(arg).tasks.filter((/** @type {{ on: string }} */ t) => t.on === 'default').length, 200)
})
