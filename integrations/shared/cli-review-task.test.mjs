// The Workflow driver's task runner (integrations/shared/cli-review-task.mjs) as mechanics only: it runs each task as the
// binary's plan says — the agent and model, the deadline, the fallback — and says what it saw of each run. What that
// means (the notes, the agents retired, the tasks abandoned) is the binary's, held by its own tests
// (cli/crates/craft-step/src/claude/).
import { test, vi } from 'vitest'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { taskRunner } from './cli-review-task.mjs'
import { observedArg } from './cli-step-noted.mjs'

/** @typedef {import('./cli-review-step.mjs').Plan} Plan @typedef {{ prompt: string, opts: Record<string, unknown> }} Call */

/** @param {Partial<Plan>} plan @param {string} [id] @returns {import('./cli-review-step.mjs').Task} */
const task = (plan, id = 'a') => ({
  id,
  label: `lens:${id}`,
  model: 'opus',
  promptFile: `/r/tasks/${id}.md`,
  schemaFile: `/r/tasks/${id}.schema.json`,
  answerFile: `/r/answers/${id}.json`,
  plan: { agent: null, model: 'opus', deadlineMs: 1800000, floorMs: 60000, fallback: 'none', ...plan },
})
const TYPED = { agent: 'craft:rust-reviewer', fallback: /** @type {const} */ ('default-degraded') }

/**
 * A sandbox whose agent answers as `answer` does, each call kept.
 * @param {(c: Call) => unknown} answer @param {{ stopped?: () => boolean }} [o]
 */
function sandbox(answer, { stopped = () => false } = {}) {
  /** @type {Call[]} */
  const calls = []
  /** @type {string[]} */
  const logs = []
  let arose = 0
  const sb = {
    args: {},
    phase() {},
    parallel: async () => [],
    log: (/** @type {string} */ l) => logs.push(l),
    agent: async (/** @type {string} */ prompt, /** @type {Record<string, unknown>} */ opts = {}) => {
      calls.push({ prompt, opts })
      return answer({ prompt, opts })
    },
  }
  const runner = taskRunner(sb, stopped, () => arose++)
  return { runner, calls, logs, arose: () => arose }
}

test("each task runs on its plan's agent and model; the default agent is no agent type, and a null model none", async () => {
  const s = sandbox(() => 'done')
  assert.equal(await s.runner.run(task({ ...TYPED, model: 'sonnet' })), 'done')
  await s.runner.run(task({ model: null }, 'b'))
  assert.deepEqual(
    s.calls.map(c => c.opts),
    [
      { label: 'lens:a', phase: 'Agents', model: 'sonnet', agentType: 'craft:rust-reviewer' },
      { label: 'lens:b', phase: 'Agents' },
    ],
  )
  assert.match(String(s.calls[0]?.prompt), /^Read the file \/r\/tasks\/a\.md and do exactly what it says/)
  assert.deepEqual(observedArg(1, s.runner.observed()), '', 'answers on the planned agent say nothing worth a command')
})

test('the launch text says only the answer file is read, not an answer handed back in the reply', async () => {
  const s = sandbox(() => 'done')
  await s.runner.run(task({}))
  const prompt = String(s.calls[0]?.prompt)
  const write = prompt.indexOf("cat > '/r/answers/a.json' <<'JSON'")
  const unread = prompt.search(/only answer read: an answer in your reply or in the final report you hand back \(SubagentHandback\) is never read/)
  assert.ok(write > 0 && unread > write, 'the reply is said to be unread after the file is named')
  assert.match(prompt, /write the file first, then hand back only the word done\.$/)
})

test('an agent that answers nothing falls back once on the default agent, on the same model', async () => {
  const s = sandbox(c => (c.opts['agentType'] ? null : 'done'))
  assert.equal(await s.runner.run(task(TYPED)), 'done')
  assert.equal(s.arose(), 1, 'a degraded fallback is said to the note keeper')
  assert.deepEqual(
    s.calls.map(c => c.opts['agentType'] ?? 'default'),
    ['craft:rust-reviewer', 'default'],
  )
  assert.deepEqual(s.calls[1]?.opts['model'], 'opus')
  assert.deepEqual(s.runner.take(), [
    { id: 'a', on: 'named', agent: 'craft:rust-reviewer', got: 'empty' },
    { id: 'a', on: 'default', agent: 'craft:rust-reviewer', got: 'answered' },
  ])
  assert.deepEqual(s.runner.observed(), [], 'taken')
  assert.ok(
    s.logs.some(l => /returned no result — re-running it once on the default agent type/.test(l)),
    s.logs.join('\n'),
  )
})

test("a fallback's agent is told its time limit counts from the first run, so less of it is left", async () => {
  const s = sandbox(c => (c.opts['agentType'] ? null : 'done'))
  await s.runner.run(task({ ...TYPED, deadlineMs: 5400000 }))
  const [first, second] = s.calls.map(c => c.prompt)
  assert.doesNotMatch(String(first), /second run/)
  assert.match(String(second), /^Read the file \/r\/tasks\/a\.md and do exactly what it says/)
  assert.match(
    String(second),
    /You are this task's second run, after its first agent gave no answer: its time limit of 90 minutes counts from that first run's start, so less than 90 minutes are left to you\.$/,
  )
  // Whole minutes cut down, as the binary's TIME LIMIT line counts them (craft_step::limit).
  const odd = sandbox(c => (c.opts['agentType'] ? null : 'done'))
  await odd.runner.run(task({ ...TYPED, deadlineMs: 5430000 }))
  assert.match(String(odd.calls[1]?.prompt), /its time limit of 90 minutes/)
  const standIn = sandbox(() => 'done')
  await standIn.runner.run(task({ agent: null, fallback: 'default-degraded', insteadOf: 'craft:rust-reviewer' }))
  assert.doesNotMatch(String(standIn.calls[0]?.prompt), /second run/, 'a plan on the default agent from the start runs its first run')
})

test('the fallback run is said before it runs, with no outcome yet', async () => {
  /** @type {unknown[]} */
  let atFallback = []
  /** @type {ReturnType<typeof taskRunner> | null} */
  let runner = null
  runner = taskRunner(
    {
      args: {},
      phase() {},
      parallel: async () => [],
      log() {},
      agent: async (_p, o) => {
        if (o?.['agentType']) throw new Error('boom')
        atFallback = runner?.observed() ?? []
        return 'done'
      },
    },
    () => false,
  )
  await runner.run(task(TYPED))
  assert.deepEqual(atFallback, [
    { id: 'a', on: 'named', agent: 'craft:rust-reviewer', got: 'threw', said: 'Error: boom' },
    { id: 'a', on: 'default', agent: 'craft:rust-reviewer' },
  ])
})

test('a quiet fallback runs the same but calls no note keeper', async () => {
  const s = sandbox(c => (c.opts['agentType'] ? null : 'done'))
  assert.equal(await s.runner.run(task({ agent: 'craft:review-task', fallback: 'default-quiet' })), 'done')
  assert.equal(s.calls.length, 2)
  assert.equal(s.arose(), 0)
})

test("a fallback's throw is raised after a throw, kept as nothing after an empty answer", async () => {
  const both = sandbox(c => {
    throw new Error(c.opts['agentType'] ? 'typed' : 'default')
  })
  await assert.rejects(both.runner.run(task(TYPED)), /default/)
  const afterNull = sandbox(c => {
    if (c.opts['agentType']) return null
    throw new Error('default')
  })
  assert.equal(await afterNull.runner.run(task(TYPED)), null)
  assert.ok(afterNull.logs.some(l => /on the default agent type threw \(Error: default\) — keeping what craft:rust-reviewer answered/.test(l)))
})

test('a plan with no fallback leaves no answer: a throw logged, never re-run', async () => {
  const s = sandbox(() => {
    throw new Error("Agent type 'team.reviewer' not found")
  })
  assert.equal(await s.runner.run(task({ agent: 'team.reviewer', model: null })), null)
  assert.equal(s.calls.length, 1)
  assert.deepEqual(s.calls[0]?.opts, { label: 'lens:a', phase: 'Agents', agentType: 'team.reviewer' })
  assert.ok(
    s.logs.some(l => l.includes("task agent 'lens:a' on team.reviewer threw: Error: Agent type")),
    s.logs.join('\n'),
  )
  assert.deepEqual(s.runner.observed(), [{ id: 'a', on: 'named', agent: 'team.reviewer', got: 'threw', said: "Error: Agent type 'team.reviewer' not found" }])
})

test('a stopped run falls back on nothing: an empty answer stays empty, a throw is raised', async () => {
  const empty = sandbox(() => null, { stopped: () => true })
  assert.equal(await empty.runner.run(task(TYPED)), null)
  assert.equal(empty.calls.length, 1)
  const threw = sandbox(
    () => {
      throw new Error('limit')
    },
    { stopped: () => true },
  )
  await assert.rejects(threw.runner.run(task(TYPED)), /limit/)
  assert.equal(threw.calls.length, 1)
})

test('a plan standing in from the start runs on the default agent, said first, its throw raised', async () => {
  const s = sandbox(() => 'done')
  await s.runner.run(task({ agent: null, fallback: 'default-degraded', insteadOf: 'their-own' }))
  assert.deepEqual(s.calls[0]?.opts, { label: 'lens:a', phase: 'Agents', model: 'opus' })
  assert.equal(s.arose(), 1)
  assert.deepEqual(s.runner.observed(), [{ id: 'a', on: 'default', agent: 'their-own', got: 'answered' }])
  assert.match(observedArg(2, s.runner.observed()), /^\{"round":2,"tasks":\[\{"id":"a","on":"default","agent":"their-own"/, 'a stand-in is worth saying')
  const plain = sandbox(() => {
    throw new Error('x')
  })
  await assert.rejects(plain.runner.run(task({})), /x/)
  assert.equal(plain.arose(), 0)
})

test("a run past its plan's deadline is abandoned and never re-run; a fallback goes out only above the floor", async () => {
  vi.useFakeTimers({ toFake: ['setTimeout', 'clearTimeout'] })
  try {
    const hang = sandbox(() => new Promise(() => {}))
    const got = hang.runner.run(task({ ...TYPED, deadlineMs: 1000, floorMs: 500 }))
    await vi.advanceTimersByTimeAsync(1000)
    assert.equal(await got, null)
    assert.equal(hang.calls.length, 1)
    assert.deepEqual(hang.runner.observed(), [{ id: 'a', on: 'named', agent: 'craft:rust-reviewer', got: 'deadline' }])
    assert.match(String(hang.logs[0]), /^⏱️ task agent 'lens:a' exhausted its 1s budget with no response/)
    assert.equal(vi.getTimerCount(), 0, 'no timer left armed')
    // Dies with 400 ms of its second left, under the 500 ms floor.
    const late = sandbox(c => (c.opts['agentType'] ? new Promise(r => setTimeout(() => r(null), 600)) : 'done'))
    const fell = late.runner.run(task({ ...TYPED, deadlineMs: 1000, floorMs: 500 }))
    await vi.advanceTimersByTimeAsync(600)
    assert.equal(await fell, null)
    assert.equal(late.calls.length, 1, 'no fallback launched')
    assert.deepEqual(late.runner.observed().at(-1), { id: 'a', on: 'default', agent: 'craft:rust-reviewer', got: 'skipped' })
    assert.ok(
      late.logs.some(l => /less than the 1s floor left of its 1s deadline budget — NOT re-dispatching/.test(l)),
      late.logs.join('\n'),
    )
  } finally {
    vi.useRealTimers()
  }
})

test('observations name only the tasks the binary reads, each with all its runs in the order seen', () => {
  assert.equal(observedArg(1, []), '')
  assert.equal(observedArg(1, [{ id: 'a', on: 'named', agent: 'x', got: 'answered' }]), '')
  assert.equal(observedArg(1, [{ id: 'a', on: 'default', got: 'empty' }]), '', 'a dead task with nothing in its place')
  assert.equal(observedArg(1, [{ id: 'a', on: 'named', agent: 'x', got: 'threw', said: 'e' }]), '', 'a consumer agent that threw')
  const fell = [
    { id: 'a', on: /** @type {const} */ ('named'), agent: 'x', got: /** @type {const} */ ('empty') },
    { id: 'b', on: /** @type {const} */ ('named'), agent: 'x', got: /** @type {const} */ ('answered') },
    { id: 'a', on: /** @type {const} */ ('default'), agent: 'x', got: /** @type {const} */ ('answered') },
    { id: 'c', on: /** @type {const} */ ('default'), got: /** @type {const} */ ('deadline') },
  ]
  assert.deepEqual(JSON.parse(observedArg(3, fell)), { round: 3, tasks: [fell[0], fell[2], fell[3]] })
})

test('the lean agent ships with the plugin: read-only tools, no project instructions, no pinned model', () => {
  const file = fileURLToPath(new URL('../claude-code/agents/review-task.md', import.meta.url))
  const head = /^---\n([\s\S]*?)\n---\n/.exec(readFileSync(file, 'utf8'))?.[1] ?? ''
  assert.match(head, /^name: review-task$/m)
  assert.match(head, /^tools: Read, Grep, Glob, Bash$/m)
  assert.match(head, /^omitClaudeMd: true$/m)
  assert.doesNotMatch(head, /^model:/m, 'each task passes its own model')
})

test("a throw's text is said folded and cut at a code point, never inside a pair, a lone surrogate replaced", async () => {
  const smile = '\u{1F600}'
  const long = `Error:   ${'a'.repeat(190)}\n\n  ${smile.repeat(50)}`
  const lone = `Error: half \ud83d of a pair`
  const said = []
  for (const text of [long, lone]) {
    const s = sandbox(c => {
      if (c.opts['agentType']) throw new Error(text.replace(/^Error: /, ''))
      return 'done'
    })
    await s.runner.run(task(TYPED))
    said.push(String(s.runner.observed()[0]?.said))
  }
  const [cut, mended] = said
  const LONE = /[\ud800-\udbff](?![\udc00-\udfff])|(?<![\ud800-\udbff])[\udc00-\udfff]/
  assert.ok(!LONE.test(String(cut)), JSON.stringify(cut))
  assert.equal(Array.from(String(cut)).length, 200, 'cut to 200 code points')
  assert.ok(String(cut).startsWith(`Error: ${'a'.repeat(190)} ${smile}`), 'its whitespace folded as the binary quotes it')
  assert.equal(mended, 'Error: half \ufffd of a pair')
  assert.doesNotThrow(() => JSON.parse(JSON.stringify({ said: cut })))
})
