// A round's degraded notes kept in the run as they arise (integrations/shared/cli-step-noted.mjs; realm @nick/craft,
// node #762): the writer's order and replacements, then each engine driven until the harness cuts it at the round's
// submit — the note step already ran, naming the kind's `note` command, before the substitute agent answered.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { runEngine } from './engine-harness.mjs'
import { keptTasks, noteKeeper, noteStep } from './cli-step-noted.mjs'

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-noted-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

test('the writer keeps notes one step at a time, the latest asked for meanwhile replacing what the run holds', async () => {
  /** @type {Array<[string[], string[]]>} */
  const steps = []
  /** @type {() => void} */
  let release = () => {}
  const keeper = noteKeeper(async (notes, replaces) => {
    steps.push([notes, replaces])
    if (steps.length === 1) await new Promise(r => (release = () => r(undefined)))
    return notes
  })
  keeper.want(['round 1: 1 task(s)'])
  keeper.want(['round 1: 2 task(s)'])
  keeper.want(['round 1: 3 task(s)'])
  release()
  await keeper.drained()
  assert.deepEqual(steps, [
    [['round 1: 1 task(s)'], []],
    [['round 1: 3 task(s)'], ['round 1: 1 task(s)']],
  ])
  keeper.want(['round 1: 3 task(s)'])
  await keeper.drained()
  assert.equal(steps.length, 2, 'what the run holds is not kept again')
  keeper.submitted()
  keeper.want(['round 2: 1 task(s)'])
  await keeper.drained()
  assert.deepEqual(steps.at(-1), [['round 2: 1 task(s)'], []], 'a submit took what the run held: nothing to replace')
})

test('what the run holds is what the binary said: a step that did not land replaces nothing it did not keep', async () => {
  /** @type {Array<[string[], string[]]>} */
  const steps = []
  /** @type {Array<string[] | null>} */
  const answers = [null, ['b'], ['c']]
  const keeper = noteKeeper(async (notes, replaces) => {
    steps.push([notes, replaces])
    return answers.shift() ?? null
  })
  keeper.want(['a'])
  await keeper.drained()
  // The binary holds only `b` of the two asked for: the next step replaces `b`, never `x`.
  keeper.want(['b', 'x'])
  await keeper.drained()
  keeper.want(['c'])
  await keeper.drained()
  assert.deepEqual(steps, [
    [['a'], []],
    [['b', 'x'], []],
    [['c'], ['b']],
  ])
})

test('once the run is stopped no note step is asked for', async () => {
  let calls = 0
  let stopped = false
  const keeper = noteKeeper(
    async notes => {
      calls++
      stopped = true
      return notes
    },
    () => stopped,
  )
  keeper.want(['a'])
  keeper.want(['b'])
  await keeper.drained()
  keeper.want(['c'])
  await keeper.drained()
  assert.equal(calls, 1, 'the step asked for while one ran, and the one after, are never sent')
})

test('a run stopped while a note step ran sends none of the notes asked for meanwhile', async () => {
  let calls = 0
  let stopped = false
  /** @type {() => void} */
  let release = () => {}
  const open = new Promise(r => (release = () => r(undefined)))
  const keeper = noteKeeper(
    async notes => {
      calls++
      await open
      return notes
    },
    () => stopped,
  )
  keeper.want(['a'])
  keeper.want(['b'])
  stopped = true
  release()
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
  assert.equal(await keep(['a'], []), null)
  assert.match(String(logs[0]), /^⚠️ the round's degraded notes could not be kept in the run \(its agent threw: agent budget exhausted/)
  const keeper = noteKeeper(keep)
  keeper.want(['a'])
  await keeper.drained()
})

test("the notes the run holds are read from the binary's {run, kept}; an answer off that schema keeps none", async () => {
  /** @type {string[]} */
  const logs = []
  /** @type {string[]} */
  const sent = []
  const say = (/** @type {string} */ l) => logs.push(l)
  const held = noteStep(serving(ran({ run: '/r', kept: ['older', 'a'] }), sent), say, 'audit', '/b/craft', '/r')
  assert.deepEqual(await held(['a', 'b'], ['z']), ['a'], 'only those of the notes asked that the binary says it holds')
  assert.equal(commandOf(String(sent[0])), "/b/craft audit note --run '/r' --degraded 'a' --degraded 'b' --replaces 'z'")
  for (const off of [{ exitCode: 0, stdout: 'done', stderr: '' }, ran({ run: '/r', kept: 'a' }), ran({ run: '/r', kept: [1] })]) {
    logs.length = 0
    assert.equal(await noteStep(serving(off, []), say, 'audit', '/b/craft', '/r')(['a'], []), null, JSON.stringify(off))
    assert.match(String(logs[0]), /its answer was not the binary's \{run, kept\}/)
  }
})

test('a note step the usage limit stopped is said as the limit, not as a death', async () => {
  /** @type {string[]} */
  const logs = []
  const keep = noteStep(serving({ limit: 'weekly limit' }, []), l => logs.push(l), 'triage', '/b/craft', '/r')
  assert.equal(await keep(['a'], []), null)
  assert.deepEqual(logs, [
    "⛔ usage limit reached (weekly limit) before the round's degraded notes were kept in the run; the submit still carries them, but a Workflow cut before it loses them",
  ])
})

/** A task naming `agentType`, an agent this plugin does not ship. @param {string} id */
const unshipped = id => ({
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

test("the submit's wait for a note step is bounded: past it the round's notes go with the submit", async () => {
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
  await tasks.run(/** @type {any} */ (unshipped('a')))
  const notes = await Promise.race([
    tasks.degraded(1),
    sleep(5000).then(() => {
      throw new Error('the submit waited on a note step that never answered')
    }),
  ])
  assert.equal(asked, 1)
  assert.match(String(notes[0]), /^round 1: 1 task\(s\) named `their-own`/)
  assert.ok(
    logs.some(l => l.includes('round 1: a degraded note step had not answered in 0s — the submit goes on')),
    logs.join('\n'),
  )
})

test('a run already stopped sends no note step for a task that ran weaker', async () => {
  let asked = 0
  const tasks = keptTasks(
    quiet([]),
    () => true,
    async notes => {
      asked++
      return notes
    },
  )
  tasks.begin(1)
  await tasks.run(/** @type {any} */ (unshipped('a')))
  assert.equal((await tasks.degraded(1)).length, 1, 'the submit still says it')
  assert.equal(asked, 0)
})

/** A service agent's answer carrying `value` as stdout. @param {unknown} value */
const ran = value => ({ exitCode: 0, stdout: JSON.stringify(value), stderr: '' })
const RESOLVED = { exitCode: 0, stdout: 'root=/p/craft\nbin=/b/craft\n', stderr: '' }
/** @typedef {{ prompt: string, opts: { agentType?: string } }} ScriptCall */
/** A task naming `agentType`, as the binary prints it. @param {string} id @param {string} kind @param {string} [agentType] */
const task = (id, kind, agentType) => ({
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
/** The values of each `flag` in `cmd`, unquoted. @param {string} cmd @param {string} flag */
const values = (cmd, flag) => [...cmd.matchAll(/ --([a-z-]+) '((?:[^']|'\\'')*)'/g)].filter(m => m[1] === flag).map(m => String(m[2]).replaceAll("'\\''", "'"))
/** The binary's answer to a note step: it holds what the step asked to keep. @param {ScriptCall} c */
const echoed = c => ran({ run: RUN, kept: values(commandOf(c.prompt), 'degraded') })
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
        return echoed(c)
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

const NOTE = /^round 1: (\d) task\(s\) on `craft:rust-reviewer` ran on the default agent type instead, without its rubric \(the first returned nothing\)/

/** What every cut round pins. @param {Awaited<ReturnType<typeof cutAtSubmit>>} got @param {string} kind @param {string} bin */
function assertKeptBeforeTheCut(got, kind, bin) {
  assert.ok(got.beforeAnswer, 'the note step ran before the substitute agent answered')
  assert.equal(got.runningAtSubmit, 0, 'the submit waits for every note step')
  assert.ok(got.notes.length >= 1, JSON.stringify(got))
  for (const cmd of got.notes) assert.ok(cmd.startsWith(`${bin} ${kind} note --run '${RUN}' --degraded '`), cmd)
  const last = String(got.notes.at(-1))
  const kept = values(last, 'degraded')
  assert.equal(kept.length, 1, last)
  assert.match(String(kept[0]), NOTE)
  assert.deepEqual(values(got.submit, 'degraded'), kept, 'the submit names the notes the run holds')
}

test('review: a round cut at its submit has kept its degraded note in the run, each note said again replacing the last', async () => {
  const tasks = [task('a', 'lens', 'rust-reviewer'), task('b', 'lens', 'rust-reviewer')]
  const got = await cutAtSubmit('review', { craftBin: '/opt/craft' }, { 'step:start': ran({ run: RUN, tasks, done: false }) }, tasks)
  assertKeptBeforeTheCut(got, 'review', '/opt/craft')
  assert.match(String(values(String(got.notes.at(-1)), 'degraded')[0]), /^round 1: 2 task\(s\)/)
  assert.equal(got.notes.length, 2, JSON.stringify(got.notes))
  assert.match(String(values(String(got.notes[0]), 'degraded')[0]), /^round 1: 1 task\(s\)/, 'kept as the first task fell back')
  assert.deepEqual(values(String(got.notes[0]), 'replaces'), [], 'the first note replaces nothing')
  assert.deepEqual(values(String(got.notes[1]), 'replaces'), values(String(got.notes[0]), 'degraded'), 'the grown note replaces the one kept before')
})

test('triage: a round cut at its submit has kept its degraded note in the run', async () => {
  const tasks = [task('gather-report', 'gatherReport', 'rust-reviewer')]
  const script = { 'step:resolve': RESOLVED, 'step:start': ran({ run: RUN, done: false, phase: 'gather', tasks }) }
  assertKeptBeforeTheCut(await cutAtSubmit('triage-findings', { report: '/r/report.md', repo: '/work/repo' }, script, tasks), 'triage', '/b/craft')
})

test('audit: a round cut at its submit has kept its degraded note in the run', async () => {
  const tasks = [task('lens-1-rust-errors-0', 'lens', 'rust-reviewer')]
  const script = { 'step:resolve': RESOLVED, 'step:start': ran({ run: RUN, done: false, phase: 'lens', pass: 1, repo: '/work/repo', tasks }) }
  assertKeptBeforeTheCut(await cutAtSubmit('audit', {}, script, tasks), 'audit', '/b/craft')
})

test('a note step that died is said, and the submit still carries its note', async () => {
  const tasks = [task('a', 'lens', 'rust-reviewer')]
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft' },
    script: {
      'step:start': ran({ run: RUN, tasks, done: false }),
      'lens:a': (/** @type {ScriptCall} */ c) => {
        if (c.opts.agentType) return null
        const file = /to (\/\S+\.json) \(create/.exec(c.prompt)?.[1]
        mkdirSync(dirname(String(file)), { recursive: true })
        writeFileSync(String(file), '{}')
        return 'done'
      },
      'step:note': { exitCode: 1, stdout: '', stderr: 'craft: /x holds no run (no state.json): no note was kept\n' },
      'step:submit:1': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve' }),
    },
  })
  assert.ok(
    run.logs.some(l => l.includes("the round's degraded notes could not be kept in the run (craft: /x holds no run")),
    run.logs.join('\n'),
  )
  const submit = commandOf(String(run.calls.find(c => c.label === 'step:submit:1')?.prompt))
  assert.match(String(values(submit, 'degraded')[0]), NOTE)
})

test('a round where only the lean task agent fell back runs no note step', async () => {
  const tasks = [task('a', 'lens')]
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft' },
    script: {
      'step:start': ran({ run: RUN, tasks, done: false }),
      'lens:a': (/** @type {ScriptCall} */ c) => {
        if (c.opts.agentType) throw new Error("agent type 'craft:review-task' not found")
        const file = /to (\/\S+\.json) \(create/.exec(c.prompt)?.[1]
        mkdirSync(dirname(String(file)), { recursive: true })
        writeFileSync(String(file), '{}')
        return 'done'
      },
      'step:submit:1': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve' }),
    },
  })
  assert.ok(
    run.calls.some(c => c.label === 'lens:a' && c.opts.agentType === undefined),
    'it fell back',
  )
  assert.ok(!run.calls.some(c => c.label === 'step:note'), run.calls.map(c => c.label).join(', '))
})

test('a task naming an agent this plugin does not ship keeps its note as it is dispatched', async () => {
  const tasks = [task('a', 'lens', 'their-own-reviewer')]
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft' },
    script: {
      'step:start': ran({ run: RUN, tasks, done: false }),
      'step:note': echoed,
      'step:submit:1': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve' }),
    },
  })
  const labels = run.calls.map(c => c.label)
  assert.ok(labels.indexOf('step:note') >= 0 && labels.indexOf('step:note') < labels.indexOf('step:submit:1'), labels.join(', '))
  const kept = values(commandOf(String(run.calls.find(c => c.label === 'step:note')?.prompt)), 'degraded')
  assert.match(String(kept[0]), /^round 1: 1 task\(s\) named `their-own-reviewer`, which this plugin does not ship/)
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
  test(`${engine}: a submit took the round's notes, so the next round's note replaces none of them`, async () => {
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
        'step:note': echoed,
        'step:submit:2': ran({ run: RUN, done: true, report: `${RUN}/report.md`, verdict: 'Approve' }),
      },
    })
    const notes = run.calls.filter(c => c.label === 'step:note').map(c => commandOf(c.prompt))
    assert.equal(notes.length, 2, notes.join('\n'))
    assert.ok(
      notes.every(n => n.startsWith(`${bin} ${engine} note `)),
      notes.join('\n'),
    )
    assert.match(String(values(String(notes[1]), 'degraded')[0]), /^round 2: 1 task\(s\)/)
    assert.deepEqual(values(String(notes[1]), 'replaces'), [], notes.join('\n'))
  })
