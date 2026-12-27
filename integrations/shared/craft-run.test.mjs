// integrations/shared/craft-run.mjs against a stand-in for bin/craft: a script that prints the events and the answer a run
// prints, with the argv it was given as its first event. The review's run first, then the triage's and the audit's.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { flagWords, runCraft } from './craft-run.mjs'
import { answerText, endOf, finishedOf, summaryOf } from './craft-run-answer.mjs'
import { delegation, taskOf } from './craft-run-delegation.mjs'
import { START, advance, progressLine } from './craft-run-events.mjs'
import { writeExecutable } from './write-executable.mjs'

const ANSWER =
  '## Verdict\n\n⛔ Block\n\nReport: /r/report.md\n\n## Findings\n\n- [High] a.rs:3 — bug (opus)\n- [Low] b.rs — nit\n\n## Notes\n\n- not a finding\n'

/** A stand-in wrapper that runs `body` (sh). @param {string} body */
function fake(body) {
  const file = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-run-')), 'craft')
  writeExecutable(file, `#!/bin/sh\n${body}\n`)
  return file
}

const EVENTS = [
  { type: 'log', line: 'run=/r' },
  { type: 'round', round: 1, phase: 'lenses', tasks: 2 },
  { type: 'task_started', id: 't1', label: 'a', agent: null, model: null, tier: 'opus' },
  { type: 'task_started', id: 't2', label: 'b', agent: null, model: null, tier: 'opus' },
  { type: 'task_finished', id: 't1', tokens: null, cost_usd: null },
  { type: 'task_failed', id: 't2', reason: 'boom' },
  { type: 'result', verdict: 'Block', report: '/r/report.md', run: '/r', findings: 2, exit_code: 1 },
]

test('a run is read to its end: the argv, each progress change, the result and the answer', async () => {
  const lines = EVENTS.map(e => `echo '${JSON.stringify(e)}' >&2`).join('\n')
  const wrapper = fake(`printf '{"type":"argv","argv":"%s"}\\n' "$*" >&2\n${lines}\nprintf '%s' '${ANSWER}'\nexit 1`)
  /** @type {string[]} */
  const seen = []
  const got = await runCraft({ backend: 'pi', args: ['--base', 'main'], cwd: os.tmpdir(), wrapper, onProgress: p => seen.push(progressLine(p)) })
  assert.equal(got.code, 1)
  assert.equal(got.answer, ANSWER)
  assert.deepEqual(got.said, [])
  assert.deepEqual(seen, [
    'craft review: starting — 0 running, 0 done',
    'craft review: lenses, round 1 — 0 running, 0 done',
    'craft review: lenses, round 1 — 1 running, 0 done',
    'craft review: lenses, round 1 — 2 running, 0 done',
    'craft review: lenses, round 1 — 1 running, 1 done',
    'craft review: lenses, round 1 — 0 running, 1 done, 1 failed',
  ])
  assert.deepEqual(summaryOf(got), { verdict: 'Block', report: '/r/report.md', run: '/r', findings: ['- [High] a.rs:3 — bug (opus)', '- [Low] b.rs — nit'] })
  assert.equal(answerText(got), ANSWER.trim())
})

test('the wrapper is given the backend, the event stream and the flags', async () => {
  const wrapper = fake('echo "$*" >&2')
  const got = await runCraft({ backend: 'opencode', args: ['--models', 'a/b'], cwd: os.tmpdir(), wrapper })
  assert.deepEqual(got.said, ['review run --backend opencode --events json --models a/b'])
})

test('a wrapper that fails before any event is said in the answer, INCOMPLETE', async () => {
  const wrapper = fake("echo 'craft: neither curl nor wget is on the PATH' >&2; exit 127")
  const got = await runCraft({ backend: 'pi', args: [], cwd: os.tmpdir(), wrapper })
  assert.equal(got.code, 127)
  assert.equal(got.result, null)
  assert.deepEqual(summaryOf(got), { verdict: 'INCOMPLETE', report: null, run: null, findings: [] })
  assert.equal(answerText(got), '## Verdict\n\nINCOMPLETE — the craft review gave no answer (exit 127):\n\ncraft: neither curl nor wget is on the PATH')
})

test('an abort stops the run', async () => {
  const wrapper = fake('exec sleep 30')
  const stop = new AbortController()
  const running = runCraft({ backend: 'pi', args: [], cwd: os.tmpdir(), wrapper, signal: stop.signal })
  stop.abort()
  await assert.rejects(running, /abort/i)
})

test('a stop ends the process and still waits for the answer it prints, its tasks given up', async () => {
  const wrapper = fake(`trap 'echo "stopped, resume with --run /r"; exit 143' TERM\necho '${JSON.stringify(TASK)}' >&2\nwhile :; do sleep 0.05; done`)
  const stop = new AbortController()
  // What each task heard as the stop was asked: given up at once, not once the process is gone.
  /** @type {boolean[]} */
  const given = []
  const got = await runCraft({
    backend: 'opencode',
    args: [],
    cwd: os.tmpdir(),
    wrapper,
    stop: stop.signal,
    onTask: (_t, signal) => {
      stop.abort()
      given.push(signal.aborted)
      return new Promise(() => {})
    },
  })
  assert.equal(got.code, 143)
  assert.equal(got.answer, 'stopped, resume with --run /r\n')
  assert.deepEqual(given, [true])
})

test('a process that does not end when asked to stop is killed, and one stopped before it began is too', async () => {
  const wrapper = fake(`trap '' TERM\necho '{"type":"phase","name":"start"}' >&2\nwhile :; do sleep 0.05; done`)
  const stop = new AbortController()
  const got = await runCraft({ backend: 'pi', args: [], cwd: os.tmpdir(), wrapper, stop: stop.signal, stopMs: 50, onProgress: () => stop.abort() })
  assert.equal(got.answer, '')
  const early = await runCraft({ backend: 'pi', args: [], cwd: os.tmpdir(), wrapper: fake('exec sleep 30'), stop: stop.signal })
  assert.notEqual(early.code, 0)
})

test('flags split as a shell splits words, quotes kept together', () => {
  assert.deepEqual(flagWords(` --base main  --path "a b" --optional='x y'z `), ['--base', 'main', '--path', 'a b', '--optional=x yz'])
  assert.deepEqual(flagWords(''), [])
})

test('an event of no known kind changes nothing; a usage limit is the line', () => {
  assert.equal(advance(START, { type: 'degraded', note: 'n' }), START)
  assert.equal(advance(START, { type: 'usage_limit', text: 'try later' }).line, 'usage limit: try later')
  assert.equal(advance(START, { type: 'phase', name: 'verify' }).phase, 'verify')
})

const TASK = { type: 'task', key: 3, id: 't1', label: 'lens a', agent: 'review-task', model: 'p/m', cwd: '/wt', prompt: 'read p.md' }

test('a delegated run hands each task to onTask and writes its reply to the binary under the key', async () => {
  // The stand-in emits a task, then says back the line it read on stdin.
  const wrapper = fake(`echo '${JSON.stringify(TASK)}' >&2\nread -r line\necho "argv:$*" >&2\nprintf 'got:%s\\n' "$line" >&2`)
  /** @type {unknown[]} */
  const seen = []
  const got = await runCraft({
    backend: 'opencode',
    args: ['--base', 'main'],
    cwd: os.tmpdir(),
    wrapper,
    onTask: (task, signal) => {
      seen.push(task, signal.aborted)
      return Promise.resolve('```craft-answer\n{}\n```')
    },
  })
  assert.deepEqual(seen, [taskOf(TASK), false])
  assert.deepEqual(got.said, [
    'argv:review run --backend opencode --events json --delegate --base main',
    `got:${JSON.stringify({ key: 3, text: '```craft-answer\n{}\n```' })}`,
  ])
})

test("a task that fails is said to the binary as its error, by the failure's message", async () => {
  const wrapper = fake(`echo '${JSON.stringify(TASK)}' >&2\nread -r line\nprintf 'got:%s\\n' "$line" >&2`)
  const got = await runCraft({
    backend: 'opencode',
    args: [],
    cwd: os.tmpdir(),
    wrapper,
    onTask: () => Promise.reject(new Error('the child session failed (provider.no-route): no route')),
  })
  assert.deepEqual(got.said, [`got:${JSON.stringify({ key: 3, error: 'the child session failed (provider.no-route): no route' })}`])
})

test('a cancelled task is aborted, and so is every task still running once the binary is gone', async () => {
  /** @type {AbortSignal[]} */
  const signals = []
  const never = new Promise(() => {})
  const d = delegation(
    (_t, signal) => {
      signals.push(signal)
      return /** @type {Promise<string>} */ (never)
    },
    () => {},
  )
  d.heard({ ...TASK, key: 1 })
  d.heard({ ...TASK, key: 2 })
  // The runner is called on the next turn; a cancel before it already aborts the task's signal.
  d.heard({ type: 'task_cancelled', key: 1 })
  await tick()
  assert.deepEqual(
    signals.map(s => s.aborted),
    [true, false],
  )
  d.stop()
  assert.deepEqual(
    signals.map(s => s.aborted),
    [true, true],
  )
})

test('a run that delegates nothing gives the binary no input and no --delegate', async () => {
  const wrapper = fake('echo "$*" >&2; if read -r line; then echo "read:$line" >&2; fi')
  const got = await runCraft({ backend: 'pi', args: [], cwd: os.tmpdir(), wrapper })
  assert.deepEqual(got.said, ['review run --backend pi --events json'])
})

test('a settled task is no longer running: a later cancel or stop leaves it be, and a cancel of no task is passed over', async () => {
  /** @type {AbortSignal[]} */
  const signals = []
  /** @type {string[]} */
  const replies = []
  const d = delegation(
    (_t, signal) => {
      signals.push(signal)
      return Promise.resolve('ok')
    },
    line => replies.push(line),
  )
  d.heard({ type: 'task_cancelled', key: 9 })
  d.heard({ ...TASK, key: 1 })
  await new Promise(resolve => setTimeout(resolve, 0))
  assert.deepEqual(replies, [JSON.stringify({ key: 1, text: 'ok' })])
  d.heard({ type: 'task_cancelled', key: 1 })
  d.stop()
  assert.equal(signals[0]?.aborted, false)
})

test("a reply with the host's identity and spend is written whole, its key first where the binary finds it", async () => {
  /** @type {string[]} */
  const replies = []
  const said = { text: 'ok', actual_models: ['p/m'], identity_source: 'context', tokens: { input: 1, output: 2, cache_read: 3, cache_write: 4 }, cost_usd: 0.5 }
  const d = delegation(
    () => Promise.resolve(said),
    line => replies.push(line),
  )
  d.heard({ ...TASK, key: 7 })
  await new Promise(resolve => setTimeout(resolve, 0))
  assert.equal(replies.length, 1)
  assert.match(replies[0] ?? '', /^\{"key":7,/)
  assert.deepEqual(JSON.parse(replies[0] ?? ''), { key: 7, ...said })
})

test('a reply that comes after the binary is gone is lost with it, not thrown', async () => {
  const wrapper = fake(`echo '${JSON.stringify(TASK)}' >&2\nexit 0`)
  const got = await runCraft({
    backend: 'opencode',
    args: [],
    cwd: os.tmpdir(),
    wrapper,
    onTask: () => new Promise(resolve => setTimeout(() => resolve('late'), 50)),
  })
  assert.equal(got.code, 0)
  await new Promise(resolve => setTimeout(resolve, 100))
})

test('a task still running when the binary exits is aborted', async () => {
  const wrapper = fake(`echo '${JSON.stringify(TASK)}' >&2\nsleep 0.2\nexit 1`)
  /** @type {AbortSignal[]} */
  const signals = []
  await runCraft({
    backend: 'opencode',
    args: [],
    cwd: os.tmpdir(),
    wrapper,
    onTask: (_t, signal) => {
      signals.push(signal)
      return new Promise(() => {})
    },
  })
  assert.equal(signals.length, 1)
  assert.equal(signals[0]?.aborted, true)
})

/** The next turn of the event loop, once the microtasks before it ran. */
const tick = () => new Promise(resolve => setTimeout(resolve, 0))

/** Each reply `d` wrote, once its tasks settled. @param {string[]} replies */
const settled = async (/** @type {string[]} */ replies, n = 1) => {
  for (let i = 0; i < 50 && replies.length < n; i++) await new Promise(resolve => setTimeout(resolve, 2))
  return replies.map(r => /** @type {unknown} */ (JSON.parse(r)))
}

test('two tasks settled out of order each reply under their own key', async () => {
  /** @type {Map<number, (text: string) => void>} */
  const open = new Map()
  /** @type {string[]} */
  const replies = []
  const d = delegation(
    t =>
      new Promise(resolve => {
        open.set(t.key, resolve)
      }),
    line => replies.push(line),
  )
  d.heard({ ...TASK, key: 1 })
  d.heard({ ...TASK, key: 2 })
  await tick()
  open.get(2)?.('two')
  open.get(1)?.('one')
  assert.deepEqual(await settled(replies, 2), [
    { key: 2, text: 'two' },
    { key: 1, text: 'one' },
  ])
})

test('a task event that is not well-formed is answered as a failure; one with no key is passed over', async () => {
  /** @type {string[]} */
  const replies = []
  let ran = 0
  const d = delegation(
    () => {
      ran++
      return Promise.resolve('x')
    },
    line => replies.push(line),
  )
  d.heard({ ...TASK, key: 4, prompt: 7 })
  d.heard({ ...TASK, key: 5, agent: 3 })
  d.heard({ ...TASK, key: '6' })
  assert.deepEqual(await settled(replies, 2), [
    { key: 4, error: 'the task event was not well-formed' },
    { key: 5, error: 'the task event was not well-formed' },
  ])
  assert.equal(ran, 0)
  assert.deepEqual(taskOf(TASK), { key: 3, id: 't1', label: 'lens a', agent: 'review-task', model: 'p/m', cwd: '/wt', prompt: 'read p.md' })
  assert.deepEqual(taskOf({ ...TASK, agent: null, model: null })?.agent, null)
  for (const field of ['id', 'label', 'cwd']) assert.equal(taskOf({ ...TASK, [field]: undefined }), null, field)
  assert.equal(taskOf({ ...TASK, model: 1 }), null)
  assert.equal(taskOf({ ...TASK, key: '3' }), null, 'a key that is no number')
})

test('a runner that throws before returning its promise fails that task, not the stream', async () => {
  /** @type {string[]} */
  const replies = []
  const d = delegation(
    () => {
      throw new Error('no model')
    },
    line => replies.push(line),
  )
  d.heard(TASK)
  assert.deepEqual(await settled(replies), [{ key: 3, error: 'no model' }])
})

test('a reply written after the binary closed its input, still alive, is lost, not thrown (EPIPE)', async () => {
  const wrapper = fake(`exec 0<&-\necho '${JSON.stringify(TASK)}' >&2\nsleep 0.5\nexit 0`)
  const got = await runCraft({
    backend: 'opencode',
    args: [],
    cwd: os.tmpdir(),
    wrapper,
    onTask: () => new Promise(resolve => setTimeout(() => resolve('late'), 100)),
  })
  assert.equal(got.code, 0)
})

test("the caller's abort while a task runs stops the run and aborts the task", async () => {
  const wrapper = fake(`echo '${JSON.stringify(TASK)}' >&2\nexec sleep 30`)
  const stop = new AbortController()
  /** @type {AbortSignal[]} */
  const signals = []
  const running = runCraft({
    backend: 'opencode',
    args: [],
    cwd: os.tmpdir(),
    wrapper,
    signal: stop.signal,
    onTask: (_t, signal) => {
      signals.push(signal)
      stop.abort()
      return new Promise(() => {})
    },
  })
  await assert.rejects(running, /abort/i)
  assert.equal(signals[0]?.aborted, true)
})

test('a task event with no number key is said and passed over; a reply that cannot be written is no unhandled rejection', async () => {
  /** @type {string[]} */
  const warned = []
  const d = delegation(
    () => Promise.resolve('x'),
    () => {
      throw new Error('stdin gone')
    },
    line => warned.push(line),
  )
  d.heard({ ...TASK, key: '3' })
  d.heard({ type: 'task_cancelled', key: null })
  d.heard({ type: 'log', line: 'not a task' })
  assert.deepEqual(warned, [
    'craft review: a task event with no number key was passed over',
    'craft review: a task_cancelled event with no number key was passed over',
  ])
  /** @type {unknown[]} */
  const unhandled = []
  const note = (/** @type {unknown} */ e) => unhandled.push(e)
  process.on('unhandledRejection', note)
  try {
    d.heard(TASK)
    await tick()
    await tick()
  } finally {
    process.off('unhandledRejection', note)
  }
  assert.deepEqual(unhandled, [])
  assert.equal(warned[2], 'craft review: the reply to task 3 could not be written: stdin gone', 'the lost reply is said')
})

/** A stand-in that says its argv, prints `events` on stderr and `answer` on stdout, and exits `code`. */
const ending = (/** @type {object[]} */ events, /** @type {string} */ answer, code = 0) =>
  fake(`echo "argv:$*" >&2\n${events.map(e => `echo '${JSON.stringify(e)}' >&2`).join('\n')}\nprintf '%s' '${answer}'\nexit ${code}`)

const PLAN = { type: 'triage_result', plan_file: '/r/plan.json', summary: '2 accepted', run: '/r', stopped: null, exit_code: 0 }
const AUDIT = { type: 'audit_result', verdict: 'Warning', report: '/r/report.md', unread: null, unjudged: null, run: '/r', stopped: null, exit_code: 0 }

test("a triage runs the binary's triage command and keeps its own last event, not a review's", async () => {
  const review = { type: 'result', verdict: 'Approve', report: null, run: null, findings: 0, exit_code: 0 }
  const wrapper = ending([{ type: 'phase', name: 'validate' }, review, PLAN], 'The plan is /r/plan.json.')
  /** @type {string[]} */
  const seen = []
  const got = await runCraft({
    kind: 'triage',
    backend: 'opencode',
    args: ['--report', '/f.md'],
    cwd: os.tmpdir(),
    wrapper,
    onProgress: p => seen.push(progressLine(p, 'triage')),
  })
  assert.deepEqual(got.said, ['argv:triage run --backend opencode --events json --report /f.md'])
  assert.deepEqual(got.result, PLAN)
  assert.deepEqual(seen, ['craft triage: validate — 0 running, 0 done'])
  assert.equal(endOf(got, 'triage'), 'plan ready')
  assert.equal(answerText(got, 'triage'), 'The plan is /r/plan.json.')
})

test("an audit runs the binary's audit command, delegating, and is titled by its verdict once it exits 0", async () => {
  const wrapper = ending([AUDIT], 'The audit is complete. Its verdict: Warning.')
  const got = await runCraft({ kind: 'audit', backend: 'opencode', args: [], cwd: os.tmpdir(), wrapper, onTask: () => Promise.resolve('') })
  assert.deepEqual(got.said, ['argv:audit run --backend opencode --events json --delegate'])
  assert.deepEqual(got.result, AUDIT)
  assert.equal(endOf(got, 'audit'), 'Warning')
})

test('a triage or an audit that did not finish is never titled or answered as finished', async () => {
  const stopped = { ...PLAN, plan_file: null, stopped: { kind: 'usage_limit', text: 'try at 5' }, exit_code: 1 }
  const resume = 'Triage stopped: try at 5.\n\nTo resume: `craft triage run --backend opencode --run /r`.'
  const halted = await runCraft({ kind: 'triage', backend: 'opencode', args: [], cwd: os.tmpdir(), wrapper: ending([stopped], resume, 1) })
  assert.equal(endOf(halted, 'triage'), 'stopped')
  assert.equal(answerText(halted, 'triage'), `⚠️ INCOMPLETE — \`craft triage run\` exited 1: this triage did not finish.\n\n${resume}`)
  // A pass that left files unread keeps its verdict in the event, and still exits 1.
  const unread = { ...AUDIT, unread: { count: 3, file: '/r/unread.txt' }, exit_code: 1 }
  const partial = await runCraft({ kind: 'audit', backend: 'opencode', args: [], cwd: os.tmpdir(), wrapper: ending([unread], 'The audit is INCOMPLETE.', 1) })
  assert.equal(endOf(partial, 'audit'), 'INCOMPLETE')
  assert.match(answerText(partial, 'audit'), /^⚠️ INCOMPLETE — `craft audit run` exited 1: this audit did not finish\.\n\nThe audit is INCOMPLETE\.$/)
  // Exit 0 with nothing finished named, or no last event at all, is no finished run either.
  const empty = await runCraft({ kind: 'triage', backend: 'opencode', args: [], cwd: os.tmpdir(), wrapper: ending([{ ...PLAN, plan_file: null }], 'x') })
  assert.equal(endOf(empty, 'triage'), 'INCOMPLETE')
  const silent = await runCraft({ kind: 'audit', backend: 'opencode', args: [], cwd: os.tmpdir(), wrapper: fake("echo 'craft: no binary' >&2; exit 127") })
  assert.equal(endOf(silent, 'audit'), 'INCOMPLETE')
  assert.equal(answerText(silent, 'audit'), '⚠️ INCOMPLETE — the craft audit gave no answer (exit 127):\n\ncraft: no binary')
})

test('a run that finished before a stop reached it is answered and titled as finished, whatever the signal made its exit', async () => {
  for (const [kind, event, end] of /** @type {const} */ ([
    ['triage', PLAN, 'plan ready'],
    ['audit', AUDIT, 'Warning'],
  ])) {
    const run = (/** @type {boolean} */ finished) =>
      runCraft({ kind, backend: 'opencode', args: [], cwd: os.tmpdir(), wrapper: ending([{ ...event, finished, exit_code: 143 }], 'the end', 143) })
    const whole = await run(true)
    assert.deepEqual([finishedOf(whole), endOf(whole, kind), answerText(whole, kind)], [true, end, 'the end'])
    const cut = await run(false)
    assert.deepEqual([finishedOf(cut), endOf(cut, kind)], [false, 'INCOMPLETE'])
    assert.match(answerText(cut, kind), /did not finish/)
  }
})

test("a delegated triage's passed-over events are said under its own name", async () => {
  const wrapper = fake(`echo '${JSON.stringify({ type: 'task', key: 'k' })}' >&2`)
  const got = await runCraft({ kind: 'triage', backend: 'opencode', args: [], cwd: os.tmpdir(), wrapper, onTask: () => Promise.resolve('x') })
  assert.deepEqual(got.said, ['craft triage: a task event with no number key was passed over'])
})

test('a run another process held is answered and titled busy, never finished, for every kind', async () => {
  const held =
    'triage could not resume: another process holds the run in /r (taking the lock in /r: …); nothing was taken, filed or marked — try again once that process lets the run go.'
  for (const [kind, event] of /** @type {Array<['triage' | 'audit', object]>} */ ([
    ['triage', { ...PLAN, plan_file: null, summary: null, exit_code: 75 }],
    ['audit', { ...AUDIT, verdict: null, report: null, exit_code: 75 }],
  ])) {
    const got = await runCraft({ kind, backend: 'opencode', args: [], cwd: os.tmpdir(), wrapper: ending([event], held, 75), onTask: () => Promise.resolve('') })
    assert.equal(got.code, 75, kind)
    assert.equal(endOf(got, kind), 'busy', kind)
    assert.equal(
      answerText(got, kind),
      `⚠️ BUSY — another process holds this ${kind}'s run: \`craft ${kind} run\` exited 75 because its step could not take the run; try again once that process lets it go.\n\n${held}`,
      kind,
    )
  }
  // The review's answer is its own `## Verdict` block, which says the run is held.
  const verdict = `## Verdict\n\n⚠️ INCOMPLETE — ${held}`
  const review = await runCraft({
    kind: 'review',
    backend: 'opencode',
    args: [],
    cwd: os.tmpdir(),
    wrapper: ending([{ type: 'result', verdict: null, report: null, run: '/r', findings: 0, exit_code: 75 }], verdict, 75),
    onTask: () => Promise.resolve(''),
  })
  assert.equal(answerText(review), verdict)
  assert.equal(summaryOf(review).verdict, 'busy', 'titled busy, not INCOMPLETE')
})
