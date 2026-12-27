// The review's footer line, server side, against a fake `ctx.rpc` shaped as opencode-v2.d.ts pins it (2.2.7).
import { afterEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { age, progressChannel, withProgress } from './progress-rpc.ts'
import { PROCESS } from './process-wide.ts'
import { REVIEW_RPC } from './review-rpc.mjs'

/** @param {{ refuse?: boolean, emitThrows?: boolean }} [o] */
function fakeRpc(o = {}) {
  /** @type {unknown[]} */
  const emitted = []
  /** @type {unknown[]} */
  const registered = []
  let disposed = 0
  const rpc = {
    register: async (/** @type {unknown} */ def, /** @type {unknown} */ handlers) => {
      if (o.refuse) throw new Error('refused')
      registered.push([def, handlers])
      return {
        dispose: async () => {
          disposed++
        },
        events: {
          emit: async (/** @type {string} */ name, /** @type {unknown} */ data) => {
            if (o.emitThrows) throw new Error('lost')
            emitted.push([name, data])
          },
        },
      }
    },
  }
  return { ctx: /** @type {any} */ ({ rpc }), emitted, registered, disposed: () => disposed }
}

test('the channel registers craft.review once and emits progress on it', async () => {
  const f = fakeRpc()
  const ch = await progressChannel(f.ctx)
  assert.deepEqual(f.registered, [[REVIEW_RPC, {}]])
  ch.say({ sessionID: 's', line: 'l', done: false })
  await new Promise(resolve => setTimeout(resolve, 0))
  assert.deepEqual(f.emitted, [['progress', { sessionID: 's', line: 'l', done: false }]])
  await ch.dispose()
  assert.equal(f.disposed(), 1)
})

test('a 2.x without ctx.rpc, a refused registration and a failed emit are silent', async () => {
  for (const ctx of [/** @type {any} */ ({}), fakeRpc({ refuse: true }).ctx, fakeRpc({ emitThrows: true }).ctx]) {
    const ch = await progressChannel(ctx)
    assert.doesNotThrow(() => ch.say({ sessionID: 's', line: 'l', done: false }))
    await ch.dispose()
  }
  await new Promise(resolve => setTimeout(resolve, 0))
})

/** A run as background.ts keeps one. @param {Partial<import('./process-wide.ts').Run>} [o] @returns {import('./process-wide.ts').Run} */
const run = o => ({
  id: 'r1',
  tool: 'review',
  sessionID: 'ses',
  directory: '/repo',
  startedAt: Date.now(),
  line: '',
  stop: new AbortController(),
  ended: false,
  ...o,
})
afterEach(() => PROCESS.says.clear())

test("a run says each progress line with its age under its session and id, then its answer's title as the end", async () => {
  /** @type {unknown[]} */
  const said = []
  const r = run({ startedAt: Date.now() - 125_000 })
  const answer = await withProgress(
    r,
    p => said.push(p),
    async progress => {
      progress('a')
      assert.equal(r.line, 'a', 'the latest line is kept on the run')
      progress('b')
      return { title: 'craft review: Approve', output: 'o' }
    },
  )
  assert.deepEqual(answer, { title: 'craft review: Approve', output: 'o' })
  assert.deepEqual(said, [
    { sessionID: 'ses', line: 'a · 2m 5s', done: false, run: 'r1' },
    { sessionID: 'ses', line: 'b · 2m 5s', done: false, run: 'r1' },
    { sessionID: 'ses', line: 'craft review: Approve', done: true, run: 'r1' },
  ])
})

test('the last line is said again while no event comes, and no more once the run ended', async () => {
  /** @type {any[]} */
  const said = []
  const r = run()
  await withProgress(
    r,
    p => said.push(p),
    async progress => {
      progress('lenses')
      r.line = 'lenses'
      await new Promise(resolve => setTimeout(resolve, 60))
      return 'end'
    },
    10,
  )
  const lines = said.filter(p => !p.done)
  assert.ok(lines.length >= 3, `said ${String(lines.length)} times`)
  assert.ok(lines.every(p => p.line.startsWith('lenses · ')))
  const count = said.length
  await new Promise(resolve => setTimeout(resolve, 40))
  assert.equal(said.length, count)
})

test('progress that comes after the end brings no line back: nothing would clear it', async () => {
  /** @type {any[]} */
  const said = []
  /** @type {((line: string) => void) | undefined} */
  let late
  const aborted = withProgress(
    run(),
    p => said.push(p),
    async progress => {
      late = progress
      progress('lenses')
      throw new Error('aborted')
    },
  )
  await assert.rejects(aborted, /aborted/)
  const count = said.length
  late?.('filing')
  assert.equal(said.length, count)
  assert.equal(said.at(-1).done, true)
})

test("progress goes to the channel of the directory's newest setup: a reload disposes the one the run began with", async () => {
  /** @type {any[]} */
  const old = []
  /** @type {any[]} */
  const fresh = []
  await withProgress(
    run(),
    p => old.push(p.line),
    async progress => {
      progress('a')
      PROCESS.says.set('/repo', p => fresh.push(p.line))
      progress('b')
      return { title: 'end', output: '' }
    },
  )
  assert.deepEqual([old, fresh], [['a · 0s'], ['b · 0s', 'end']])
})

test('an age reads in seconds, minutes and hours', () => {
  assert.deepEqual([0, 59_999, 60_000, 725_000, 3_720_000].map(age), ['0s', '59s', '1m 0s', '12m 5s', '1h 2m'])
})

test('a string answer ends on its first line, a failure on why it stopped, and silence says no end', async () => {
  /** @type {any[]} */
  const said = []
  const say = (/** @type {unknown} */ p) => said.push(p)
  await withProgress(run(), say, async progress => {
    progress('x')
    return '\n## Verdict\nmore'
  })
  assert.equal(said.at(-1).line, '## Verdict')
  await assert.rejects(
    withProgress(run(), say, async progress => {
      progress('x')
      throw new Error('aborted')
    }),
    /aborted/,
  )
  assert.deepEqual(said.at(-1), { sessionID: 'ses', line: 'review: stopped — aborted', done: true, run: 'r1' })
  const before = said.length
  await withProgress(run(), say, async () => 'quiet')
  assert.equal(said.length, before, 'no progress, no end line')
})

test('without a channel the run still keeps its latest line', async () => {
  const r = run()
  await withProgress(r, undefined, async progress => (progress('x'), ''))
  assert.equal(r.line, 'x')
})
