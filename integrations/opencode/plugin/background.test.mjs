// A craft run that outlives its tool call, against a fake 2.x context: when the call returns, what it answers, how the
// end is delivered and kept, what a later setup reports, and the `craft-run` tool.
import { afterEach, beforeEach, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import { launch } from './background.ts'
import { PROCESS } from './process-wide.ts'
import { endsWithItsTurn, startOf, wordsOf } from './process-info.ts'
import { reportStray } from './run-delivery.ts'
import { RUN_CONTROL } from './tools.ts'

/** @typedef {import('./host.ts').ToolCall} ToolCall */
/** @typedef {Parameters<typeof launch>[0]} Launch */

const tick = (ms = 0) => new Promise(resolve => setTimeout(resolve, ms))
const GONE = Object.assign(new Error('Session not found'), { _tag: 'SessionNotFoundError' })

beforeEach(() => {
  vi.stubEnv('CRAFT_OPENCODE_WAIT', '')
})
afterEach(() => {
  vi.unstubAllEnvs()
  PROCESS.runs.clear()
})

/**
 * A fake 2.x: `refuse` answers each delivery in turn with an error or null; the storage pages one entry at a time.
 * @param {{ version?: string, parentID?: string, refuse?: (Error | null)[], storage?: Map<string, any>, directory?: string }} [o]
 */
function fake2x(o = {}) {
  /** @type {any[]} */
  const sent = []
  const kept = o.storage ?? new Map()
  const ctx = /** @type {any} */ ({
    app: { version: o.version ?? '2.6.6' },
    location: { directory: o.directory ?? '/repo' },
    session: {
      get: async () => ({ id: 'ses', ...(o.parentID ? { parentID: o.parentID } : {}) }),
      synthetic: async (/** @type {any} */ m) => {
        const e = o.refuse?.shift()
        if (e) throw e
        sent.push(m)
      },
    },
    storage: {
      set: async (/** @type {string} */ k, /** @type {unknown} */ v) => void kept.set(k, structuredClone(v)),
      remove: async (/** @type {string} */ k) => void kept.delete(k),
      scan: async (/** @type {{ prefix: string, after?: string }} */ { prefix, after }) => {
        const keys = [...kept.keys()].filter(k => k.startsWith(prefix)).sort()
        const at = after === undefined ? 0 : keys.indexOf(after) + 1
        const entries = keys.slice(at, at + 1).map(key => ({ key, value: kept.get(key) }))
        return at + 1 < keys.length ? { entries, next: keys[at] } : { entries }
      },
    },
  })
  return { ctx, sent, kept }
}

/** A run under the test's hand: what its work was called with, and its end. */
function handled() {
  /** @type {(a: any) => void} */
  let end = () => {}
  /** @type {(e: unknown) => void} */
  let fail = () => {}
  /** @type {ToolCall[]} */
  const calls = []
  const work = (/** @type {ToolCall} */ call) => {
    calls.push(call)
    return /** @type {Promise<any>} */ (
      new Promise((resolve, reject) => {
        end = resolve
        fail = reject
      })
    )
  }
  return { work, calls, call: () => /** @type {ToolCall} */ (calls[0]), end: (/** @type {any} */ a) => end(a), fail: (/** @type {unknown} */ e) => fail(e) }
}

/** @type {string[]} */
const logged = []
/** @param {any} ctx @param {Launch['work']} work @param {Partial<Launch>} [o] @returns {Launch} */
const call = (ctx, work, o) => ({
  ctx,
  tool: 'review',
  sessionID: 'ses',
  signal: new AbortController().signal,
  work,
  headless: async () => false,
  pace: { startMs: 20, retryMs: [1, 1], log: l => logged.push(l) },
  ...o,
})
/** @param {any} a */
const textOf = a => (typeof a === 'string' ? a : a.output)
/** Waits until `check` no longer throws. @param {() => void} check */
const until = check => vi.waitFor(check, { interval: 2 })
/** Whether `p` has settled by now. @param {Promise<unknown>} p */
const settledBy = (p, ms = 40) => Promise.race([p.then(() => true), tick(ms).then(() => false)])

/** A started background run. @param {ReturnType<typeof fake2x>} f @param {Partial<Launch>} [o] */
async function underway(f, o) {
  const h = handled()
  const answer = launch(call(f.ctx, h.work, o))
  await tick()
  h.call().launched?.()
  h.call().progress?.('craft review: lenses')
  h.call().identified?.('/r/run-1')
  const id = /** @type {string} */ (/ run (\S+) has started/.exec(textOf(await answer))?.[1])
  return { ...h, id }
}

test('the call returns once the binary named its run, and says what started, where, and that the answer comes by itself', async () => {
  const f = fake2x()
  const h = handled()
  const answer = launch(call(f.ctx, h.work))
  await tick(40)
  assert.equal(await settledBy(answer), false, 'the checks before the launch are waited for, however long')
  h.call().launched?.()
  h.call().identified?.('/r/run-1')
  const said = textOf(await answer)
  assert.match(said, /^craft's `review` run review-[0-9a-f]{6} has started .*run directory is \/r\/run-1/)
  assert.match(said, /do not poll, sleep or start it again/)
  assert.match(said, /`craft-run` tool/)
  assert.deepEqual(f.sent, [])
})

test('a launched binary that names nothing holds the call no longer than the bound; its directory is recorded when it comes', async () => {
  const f = fake2x()
  const h = handled()
  const answer = launch(call(f.ctx, h.work))
  await tick()
  h.call().launched?.()
  assert.match(textOf(await answer), /its run directory is not named yet/)
  await until(() => assert.equal(f.kept.size, 1))
  h.call().identified?.('/r/late')
  await until(() => assert.equal([...f.kept.values()][0].dir, '/r/late'))
})

test("a refusal or a failure before the start is the call's own answer: no message, no record", async () => {
  const f = fake2x()
  assert.equal(await launch(call(f.ctx, async () => 'refused')), 'refused')
  await assert.rejects(
    launch(
      call(f.ctx, async c => {
        c.launched?.()
        throw new Error('no binary')
      }),
    ),
    /no binary/,
  )
  await tick(5)
  assert.deepEqual([f.sent, f.kept.size, PROCESS.runs.size], [[], 0, 0])
})

test('the end arrives once, as the very answer in its wrapper, and leaves no record', async () => {
  const f = fake2x()
  const r = await underway(f)
  await until(() => assert.equal(f.kept.size, 1))
  r.end({ title: 'craft review: Approve', output: '## Verdict\n\nApprove' })
  await until(() => assert.equal(PROCESS.runs.size, 0))
  assert.equal(f.sent.length, 1)
  const [m] = f.sent
  assert.equal(m.sessionID, 'ses')
  assert.match(m.id, /^msg_/)
  assert.equal(m.description, 'craft review: Approve')
  assert.equal(m.text, `<background-result kind="craft-review" run="${r.id}" state="completed">\n## Verdict\n\nApprove\n</background-result>`)
  assert.deepEqual([f.kept.size, PROCESS.runs.size], [0, 0])
})

test('a run that breaks after the call returned says so with the way to go on', async () => {
  const f = fake2x()
  const r = await underway(f)
  r.fail(new Error('spawn lost'))
  await until(() => assert.equal(f.sent.length, 1))
  assert.match(
    f.sent[0].text,
    /state="failed">\nThe run failed: spawn lost\n\nTo go on with it: the `review` tool again with `args` set to `--run '\/r\/run-1'`\.\n/,
  )
})

test("the call's abort ends the run while the call waits, and no longer reaches it once it returned", async () => {
  const f = fake2x()
  const user = new AbortController()
  const h = handled()
  void launch(call(f.ctx, h.work, { signal: user.signal })).catch(() => undefined)
  await tick()
  assert.equal(h.call().signal?.aborted, false)
  user.abort()
  assert.equal(h.call().signal?.aborted, true)
  const later = new AbortController()
  const r = await underway(f, { signal: later.signal })
  later.abort()
  assert.equal(r.call().signal?.aborted, false)
  assert.equal(r.call().stop?.aborted, false)
})

test('a delivery is tried again under one id; when every try fails it is logged and its text kept for the next setup, which delivers it once', async () => {
  logged.length = 0
  const down = new Error('database is locked')
  const f = fake2x({ refuse: [down, null] })
  const r = await underway(f)
  r.end('answer one')
  await until(() => assert.equal(PROCESS.runs.size, 0))
  assert.equal(f.sent.length, 1)
  assert.deepEqual(logged, [])

  const g = fake2x({ refuse: [down, down, down] })
  const s = await underway(g)
  s.end('answer two')
  await until(() => assert.equal(PROCESS.runs.size, 0))
  assert.equal(g.sent.length, 0)
  assert.match(logged.join('\n'), new RegExp(`the end of ${s.id} could not be put into session ses: database is locked`))
  assert.equal(g.kept.size, 1)
  await reportStray(g.ctx, g.ctx.storage)
  assert.match(g.sent[0].text, /state="completed">\nanswer two\n/)
  await reportStray(g.ctx, g.ctx.storage)
  assert.equal(g.sent.length, 1)
})

test('an answer that can be neither kept nor delivered is in the log; a session that is gone is not tried again', async () => {
  logged.length = 0
  const f = fake2x({ refuse: [new Error('x'), new Error('x'), new Error('x')] })
  f.ctx.storage.set = async () => {
    throw new Error('disk full')
  }
  const r = await underway(f)
  r.end('the only copy')
  await until(() => assert.equal(PROCESS.runs.size, 0))
  assert.match(logged.join('\n'), /could not be kept: disk full\n<background-result[^]*the only copy/)
  const g = fake2x({ refuse: [GONE] })
  const s = await underway(g)
  s.end('nobody')
  await until(() => assert.equal(PROCESS.runs.size, 0))
  assert.deepEqual([g.sent.length, g.kept.size], [0, 0], 'no second try, no record')
})

test('a run whose server went away is reported once, with its resume, by a setup of its own directory alone', async () => {
  const f = fake2x()
  await underway(f)
  await until(() => assert.equal(f.kept.size, 1))
  // The next server: another process, its registry empty, this one's record there.
  for (const [k, v] of f.kept) f.kept.set(k, { ...v, pid: 2 ** 30 })
  PROCESS.runs.clear()
  const other = fake2x({ storage: f.kept, directory: '/elsewhere' })
  await reportStray(other.ctx, other.ctx.storage)
  assert.deepEqual([other.sent.length, f.kept.size], [0, 1])
  const next = fake2x({ storage: f.kept })
  await reportStray(next.ctx, next.ctx.storage)
  assert.equal(next.sent.length, 1)
  assert.match(
    next.sent[0].text,
    /state="lost">\nThe run was lost: OpenCode stopped while it was going[^]*the `review` tool again with `args` set to `--run '\/r\/run-1'`/,
  )
  await reportStray(next.ctx, next.ctx.storage)
  assert.deepEqual([next.sent.length, f.kept.size], [1, 0])
})

test('a reload reports no live run as lost, nor one another running server owns; a reused pid does not shield a dead one', async () => {
  const f = fake2x()
  const r = await underway(f)
  await until(() => assert.equal(f.kept.size, 1))
  await reportStray(f.ctx, f.ctx.storage)
  assert.deepEqual(f.sent, [], 'this process still runs it')
  r.end('done')
  await until(() => assert.equal(f.sent.length, 1, 'and its end still comes'))

  const g = fake2x()
  await underway(g)
  await until(() => assert.equal(g.kept.size, 1))
  PROCESS.runs.clear()
  const [key, record] = [...g.kept][0] ?? []
  const parent = process.ppid
  g.kept.set(String(key), { ...record, pid: parent, processStart: await startOf(parent) })
  await reportStray(g.ctx, g.ctx.storage)
  assert.deepEqual(g.sent, [], 'its server runs')
  g.kept.set(String(key), { ...record, pid: parent, processStart: 'an earlier start' })
  await reportStray(g.ctx, g.ctx.storage)
  assert.equal(g.sent.length, 1)
})

test('every stray record is read, page after page, and a malformed one passed over', async () => {
  const base = { tool: 'audit', sessionID: 'ses', directory: '/repo', startedAt: 0, pid: 2 ** 30, processStart: '' }
  const storage = new Map(
    /** @type {[string, any][]} */ ([
      ['run:a', { ...base, id: 'a', messageID: 'msg_a' }],
      ['run:b', 'junk'],
      ['run:c', { ...base, id: 'c', messageID: 'msg_c' }],
    ]),
  )
  const f = fake2x({ storage })
  await reportStray(f.ctx, f.ctx.storage)
  assert.deepEqual(
    f.sent.map(m => m.id),
    ['msg_a', 'msg_c'],
  )
  assert.match(f.sent[0].text, /Its run directory was never named/)
})

test('the call waits for the end where returning would lose the answer', async () => {
  /** @type {[string, Parameters<typeof fake2x>[0], Partial<Launch>, ((ctx: any) => void)?][]} */
  const cases = [
    ['a caller that is itself a child', { parentID: 'ses_p' }, {}],
    ['a server that ends with the turn', {}, { headless: async () => true }],
    ['a host that wakes the caller for every child', { version: '2.4.3' }, {}],
    ['a 2.x without synthetic', {}, {}, ctx => delete ctx.session.synthetic],
    ['a 2.x without storage', {}, {}, ctx => delete ctx.storage],
    [
      'a caller that cannot be read',
      {},
      {},
      ctx => {
        ctx.session.get = () => Promise.reject(new Error('x'))
      },
    ],
  ]
  for (const [name, o, l, change] of cases) {
    const f = fake2x(o)
    change?.(f.ctx)
    const h = handled()
    const answer = launch(call(f.ctx, h.work, l))
    await tick(5)
    h.call().launched?.()
    h.call().identified?.('/r/run-1')
    assert.equal(await settledBy(answer), false, name)
    h.end('the answer')
    assert.equal(await answer, 'the answer', name)
    assert.deepEqual([f.sent, f.kept.size], [[], 0], name)
  }
  vi.stubEnv('CRAFT_OPENCODE_WAIT', '1')
  const f = fake2x()
  const h = handled()
  const answer = launch(call(f.ctx, h.work))
  await tick(5)
  h.call().identified?.('/r/run-1')
  assert.equal(await settledBy(answer), false, 'CRAFT_OPENCODE_WAIT')
  h.end('asked')
  assert.equal(await answer, 'asked')
})

test("a private server is told by its parent's words, and only there: `opencode run --standalone`", async () => {
  const serve = ['/$bunfs/root/opencode', 'serve', '--stdio', '--port', '0']
  assert.equal(await endsWithItsTurn(serve, async () => ['opencode', 'run', '--standalone', 'review it']), true)
  assert.equal(await endsWithItsTurn(serve, async () => ['opencode', '--standalone']), false, 'a TUI on a private server')
  assert.equal(await endsWithItsTurn(serve, async () => ['run']), false, "the program's own name is no word of it")
  assert.equal(await endsWithItsTurn(['opencode', 'serve', '--service'], async () => ['opencode', 'run']), false)
})

test('a process is read by its pid, and one that is not there has no words and no start', async () => {
  assert.equal((await wordsOf(process.pid)).length > 0, true)
  const start = await startOf(process.pid)
  assert.notEqual(start, '')
  assert.equal(await startOf(process.pid), start)
  assert.deepEqual([await wordsOf(2 ** 30), await startOf(2 ** 30)], [[], ''])
})

/** What `craft-run` answers. @param {Record<string, string>} args @param {string} [sessionID] */
const control = async (args, sessionID = 'ses') => textOf(await RUN_CONTROL.run(/** @type {any} */ ({}), args, { sessionID }))

test('craft-run tells the state of every run going, or of the one named', async () => {
  assert.match(await control({ action: 'status' }), /^No craft run is going/)
  const f = fake2x()
  const one = await underway(f)
  const two = await underway(f, { sessionID: 'ses_other', tool: 'audit' })
  const all = await control({ action: 'status' })
  assert.match(all, new RegExp(`- ${one.id} — craft review: lenses\\n  0s so far; run directory: /r/run-1; session ses\\n- ${two.id} — `))
  const named = await control({ action: 'status', id: two.id })
  assert.ok(named.includes(two.id) && !named.includes(one.id))
  assert.match(await control({ action: 'status', id: 'review-none' }), /^review-none is not going\.\nGoing now:/)
  one.end('x')
  two.end('x')
  await until(() => assert.equal(PROCESS.runs.size, 0))
  assert.match(await control({ action: 'status' }), /^No craft run is going/)
  assert.match(await control({ action: 'pause' }), /^Nothing was done/)
})

test("craft-run stops the session's only run, or the one named; with several it lists them; the end says it was stopped", async () => {
  const f = fake2x()
  const one = await underway(f)
  const other = await underway(f, { sessionID: 'ses_other' })
  const two = await underway(f)
  assert.match(await control({ action: 'stop' }), /^Nothing was stopped: name one run by its `id`\. Going now:/)
  assert.equal(one.call().stop?.aborted || two.call().stop?.aborted, false)
  assert.match(await control({ action: 'stop', id: two.id }), new RegExp(`^${two.id} is being stopped`))
  assert.equal(two.call().stop?.aborted, true)
  assert.equal(two.call().signal?.aborted, false, 'its answer is still waited for')
  two.end({ title: 'craft review: INCOMPLETE', output: 'INCOMPLETE — resume with /r/run-1' })
  await until(() => assert.equal(f.sent.length, 1))
  assert.equal(
    f.sent[0].text,
    `<background-result kind="craft-review" run="${two.id}" state="stopped">\nThe run was stopped on request before its end.\n\nINCOMPLETE — resume with /r/run-1\n</background-result>`,
  )
  assert.match(await control({ action: 'stop' }), new RegExp(`^${one.id} is being stopped`))
  assert.equal(other.call().stop?.aborted, false, "another session's run is stopped by its id alone")
  one.end('INCOMPLETE — killed')
  await until(() => assert.equal(f.sent.length, 2))
  assert.match(f.sent[1].text, /INCOMPLETE — killed\n\nTo go on with it: the `review` tool again/, 'a killed binary named no resume')
})
