// The 2.x side of the host against a fake `ctx` shaped as opencode-v2.d.ts pins it (observed on 2.2.7).
import { afterEach, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { ChildSessionFailed, finishedReply, v2Host, v2Setup, v2Tool } from './host-v2.ts'
import { PROCESS } from './process-wide.ts'
import { keepsChildrenQuiet } from './quiet-child.ts'
import { TOOLS } from './tools.ts'

/** @type {string[]} */
const made = []
afterEach(() => {
  for (const dir of made.splice(0)) fs.rmSync(dir, { recursive: true, force: true })
})
/** A scratch home for the work hook's record on disk. */
const home = () => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-v2-home-')))
  made.push(dir)
  return dir
}
/** Where the work hook keeps what a session was told, under `dir`. @param {string} dir */
const saidIn = dir => path.join(dir, '.craft/said')

/**
 * v2Setup with the work hook's record in a home of its own, never the user's.
 * @param {import('./opencode-v2.js').V2Context} ctx
 * @param {readonly import('./host.ts').ToolSpec[]} tools
 * @param {import('./host.ts').WorkHook} work
 * @param {string} [dir]
 */
const setup = (ctx, tools, work, dir = saidIn(home())) => v2Setup(ctx, tools, work, undefined, dir)

const assistant = (/** @type {string} */ text) => ({
  type: 'assistant',
  finish: 'stop',
  content: [
    { type: 'reasoning', text: 'hm' },
    { type: 'text', text },
  ],
})

// The entry that ends a session's context once its agent loop succeeded, as 2.2.7 returns it (realm @nick/craft, nodes
// #626, #627).
const IDLE = { type: 'idle', outcome: 'succeeded' }
/** A finished child's context: the prompt, the reply, the idle entry. @param {string} text */
const answered = text => [{ type: 'user' }, assistant(text), IDLE]

/** @param {unknown[][]} contexts what successive `context` reads return */
function fakeCtx(contexts = []) {
  /** @type {unknown[]} */
  const sent = []
  /** @type {any[]} */
  const tools = []
  /** @type {Record<string, (input: any) => unknown>} */
  const hooks = {}
  /** @type {any[]} */
  const queue = []
  // A read of the event stream that found it empty, answered by the next `emit`.
  /** @type {((next: IteratorResult<any>) => void) | undefined} */
  let waiting
  // The types the stream was subscribed to: as the host does, an event of another type never reaches it.
  /** @type {string[]} */
  let subscribed = []
  const emit = (/** @type {any} */ event) => {
    if (!subscribed.includes(event.type)) return
    if (waiting) {
      const answer = waiting
      waiting = undefined
      answer({ done: false, value: event })
    } else queue.push(event)
  }
  let disposed = 0
  let closed = 0
  const reg = {
    dispose: () => {
      disposed++
      return Promise.resolve()
    },
  }
  const ctx = /** @type {import('./opencode-v2.js').V2Context} */ (
    /** @type {unknown} */ ({
      app: { version: '2.2.7' },
      location: { directory: '/repo', project: { directory: '/root' } },
      agent: { list: () => Promise.resolve({ location: { directory: '/repo' }, data: [{ id: 'build' }, { id: 'review-task' }] }) },
      tool: {
        transform: (/** @type {any} */ edit) => {
          edit({ add: (/** @type {any} */ d) => tools.push(d) })
          return Promise.resolve(reg)
        },
      },
      session: {
        create: (/** @type {unknown} */ input) => {
          sent.push(['create', input])
          return Promise.resolve({ id: 'ses_1' })
        },
        get: (/** @type {{ sessionID: string }} */ { sessionID }) => {
          if (sessionID === 'ses_broken') return Promise.reject(new Error('no such session'))
          if (sessionID === 'ses_task') return Promise.resolve({ id: sessionID, agent: 'review-task' })
          return Promise.resolve(sessionID === 'ses_set' ? { id: sessionID, model: { providerID: 'p', id: 'm', variant: 'default' } } : { id: sessionID })
        },
        prompt: (/** @type {unknown} */ input) => {
          sent.push(['prompt', input])
          return Promise.resolve()
        },
        wait: () => {
          sent.push(['wait'])
          return Promise.resolve()
        },
        interrupt: (/** @type {unknown} */ input) => {
          sent.push(['interrupt', input])
          return Promise.resolve({ interrupted: true })
        },
        context: () => Promise.resolve(contexts.shift() ?? []),
        hook: (/** @type {string} */ name, /** @type {any} */ cb) => {
          hooks[name] = cb
          return Promise.resolve(reg)
        },
      },
      event: {
        subscribe: (/** @type {{ types: string[] }} */ { types }) => {
          subscribed = types
          // Events queued before the subscription are filtered the same way.
          queue.splice(0, queue.length, ...queue.filter(event => types.includes(event.type)))
          return {
            [Symbol.asyncIterator]: () => ({
              next: () =>
                queue.length
                  ? Promise.resolve({ done: false, value: queue.shift() })
                  : new Promise(resolve => {
                      waiting = resolve
                    }),
              return: () => {
                closed++
                waiting?.({ done: true, value: undefined })
                waiting = undefined
                return Promise.resolve({ done: true, value: undefined })
              },
            }),
          }
        },
      },
    })
  )
  return { ctx, sent, tools, hooks, queue, emit, disposed: () => disposed, closed: () => closed }
}

test('a child session is created with its agent and model, prompted, and read once it has finished', async () => {
  // The first read finds only the admitted prompt: `wait` can return before the loop starts.
  const f = fakeCtx([[{ type: 'user' }], answered('VERDICT: APPROVE')])
  /** @type {string[]} */
  const named = []
  const text = await v2Host(f.ctx, 0).runChild({
    title: 'craft:rust-reviewer',
    agent: 'rust-reviewer',
    prompt: 'p',
    model: { providerID: 'anthropic', modelID: 'claude-x' },
    onSession: id => named.push(id),
  })
  assert.equal(text, 'VERDICT: APPROVE')
  assert.deepEqual(named, ['ses_1'])
  assert.deepEqual(f.sent, [
    ['create', { title: 'craft:rust-reviewer', agent: 'rust-reviewer', model: { providerID: 'anthropic', id: 'claude-x' } }],
    ['prompt', { sessionID: 'ses_1', text: 'p' }],
    ['wait'],
    ['wait'],
  ])
})

test("a child nests under its parent, and the caller's model is the one its session records", async () => {
  const f = fakeCtx([answered('x')])
  const host = v2Host(f.ctx, 0)
  await host.runChild({ title: 't', agent: '', prompt: 'p', parentID: 'ses_parent' })
  assert.deepEqual(f.sent[0], ['create', { title: 't', parentID: 'ses_parent' }])
  assert.deepEqual(await host.callerModel('ses_set'), { providerID: 'p', modelID: 'm', variant: 'default' }, 'its variant kept')
  assert.equal(await host.callerModel('ses_unset'), undefined, 'a session that set none runs on the runtime default')
  assert.deepEqual(await host.agents?.(), ['build', 'review-task'], "the runtime's agents by id")
})

test("a model's variant goes to the session with it", async () => {
  const f = fakeCtx([answered('x')])
  await v2Host(f.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', model: { providerID: 'p', modelID: 'm', variant: 'high' } })
  assert.deepEqual(f.sent[0], ['create', { title: 't', model: { providerID: 'p', id: 'm', variant: 'high' } }])
})

test('where the host keeps a marked child quiet, a nested child carries the mark under its own id, and one without a parent none', async () => {
  const f = fakeCtx([answered('x'), answered('y'), answered('z')])
  f.ctx.app.version = '2.6.6+97df9af'
  await v2Host(f.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', parentID: 'ses_parent' })
  const made = /** @type {any} */ (f.sent[0])[1]
  assert.match(made.id, /^ses_[0-9a-f]{32}$/)
  assert.deepEqual(made, {
    title: 't',
    parentID: 'ses_parent',
    id: made.id,
    metadata: { codemodeAgent: { childID: made.id, structured: false, kind: 'agent' } },
  })
  f.sent.length = 0
  await v2Host(f.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p' })
  assert.deepEqual(f.sent[0], ['create', { title: 't' }])
})

test('a host version is read for the mark: 2.5.1 and later keep it quiet, an older or unreadable one is not trusted to', () => {
  for (const v of ['2.5.1', '2.5.2', '2.6.0', '2.6.6+97df9af', '3.0.0']) assert.equal(keepsChildrenQuiet(v), true, v)
  for (const v of ['2.4.3', '2.4.9', '2.5.0', '1.19.5', '0.0.0-dev', 'local', '', undefined]) assert.equal(keepsChildrenQuiet(v), false, String(v))
})

test('the default agent and model are left to the session', async () => {
  const f = fakeCtx([answered('x')])
  await v2Host(f.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p' })
  assert.deepEqual(f.sent[0], ['create', { title: 't' }])
})

test('only an idle loop has a reply: the last assistant message before the idle entry', () => {
  assert.equal(finishedReply([]), null)
  assert.equal(finishedReply([{ type: 'user' }]), null, 'admitted, the loop not started')
  assert.equal(finishedReply([{ type: 'user' }, assistant('mid-loop')]), null, 'an assistant message ends a step, not the loop')
  assert.equal(finishedReply(answered(' a ')), 'a', 'the reply sits behind the idle entry')
  assert.equal(finishedReply([{ type: 'user' }, assistant('first'), { type: 'tool' }, assistant('last'), IDLE]), 'last')
  assert.equal(finishedReply([{ type: 'user' }, IDLE]), '', 'idle, said nothing')
})

test('only a succeeded loop has a reply: an interrupted one, or an outcome this reader does not know, is a named error', () => {
  for (const outcome of ['interrupted', 'completed', undefined]) {
    assert.throws(
      () => finishedReply([{ type: 'user' }, assistant('half'), { type: 'idle', ...(outcome ? { outcome } : {}) }]),
      (/** @type {unknown} */ e) =>
        e instanceof ChildSessionFailed &&
        e.type === `outcome ${outcome ?? 'none'}` &&
        e.message === `the child session failed (outcome ${outcome ?? 'none'}): the agent loop ended without succeeding`,
      String(outcome),
    )
  }
})

test('a child given up before its session exists is never made, and one given up while it was made is never prompted', async () => {
  const before = fakeCtx()
  const stop = new AbortController()
  stop.abort()
  await assert.rejects(v2Host(before.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', signal: stop.signal }), /stopped at its deadline/)
  assert.deepEqual(before.sent, [])
  const during = fakeCtx()
  const late = new AbortController()
  const create = during.ctx.session.create.bind(during.ctx.session)
  during.ctx.session.create = async input => {
    const made = await create(input)
    late.abort()
    return made
  }
  await assert.rejects(v2Host(during.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', signal: late.signal }), /stopped at its deadline/)
  assert.deepEqual(
    during.sent.map(e => /** @type {unknown[]} */ (e)[0]),
    ['create'],
    'made, never prompted',
  )
})

test('a failed loop throws its error, by type and message', () => {
  const failed = [{ type: 'user' }, { type: 'idle', outcome: 'failed', error: { type: 'provider.no-route', message: 'no route to model x' } }]
  assert.throws(
    () => finishedReply(failed),
    (/** @type {unknown} */ e) =>
      e instanceof ChildSessionFailed &&
      e.type === 'provider.no-route' &&
      e.detail === 'no route to model x' &&
      e.message === 'the child session failed (provider.no-route): no route to model x',
  )
  assert.throws(() => finishedReply([{ type: 'idle', outcome: 'failed' }]), /the child session failed \(unknown\)$/)
})

test("a failed loop's message carries the provider's status and its body's codes, its type kept", () => {
  // The idle entry OpenCode 2.2.7 kept for a task of a craft run on a `deepseek` model refused for its balance (its
  // session store, run `1795546808-1491547`; realm @nick/craft, node #639).
  const body = '{"error":{"message":"Insufficient Balance (request_id: a18f)","type":"insufficient_balance_error","param":null,"code":"invalid_request_error"}}'
  const error = { type: 'provider.quota', message: 'Insufficient Balance (request_id: a18f)', status: 402, response: { body } }
  assert.throws(
    () => finishedReply([{ type: 'user' }, { type: 'idle', outcome: 'failed', error }]),
    (/** @type {unknown} */ e) =>
      e instanceof ChildSessionFailed &&
      e.type === 'provider.quota' &&
      e.message ===
        'the child session failed (provider.quota; status 402; insufficient_balance_error; invalid_request_error): Insufficient Balance (request_id: a18f)',
  )
})

test("the idle entry 2.4.3 keeps for a provider's 402 is read whole", () => {
  // As OpenCode 2.4.3 kept it in its session store for a stand-in provider answering deepseek's 402 body (observed;
  // realm @nick/craft, node #639).
  const idle = JSON.parse(
    '{"time":{"created":1796568824640},"outcome":"failed","error":{"type":"provider.quota","message":"Insufficient Balance","status":402,"response":{"body":"{\\"error\\": {\\"message\\": \\"Insufficient Balance\\", \\"type\\": \\"insufficient_balance_error\\", \\"param\\": null, \\"code\\": \\"invalid_request_error\\"}}"}}}',
  )
  assert.throws(
    () => finishedReply([{ type: 'user' }, { type: 'idle', ...idle }]),
    (/** @type {unknown} */ e) =>
      e instanceof ChildSessionFailed &&
      e.message === 'the child session failed (provider.quota; status 402; insufficient_balance_error; invalid_request_error): Insufficient Balance',
  )
})

test('a child whose loop failed rejects with that error, not a silent empty reply', async () => {
  const f = fakeCtx([
    [{ type: 'user' }],
    [{ type: 'user' }, { type: 'idle', outcome: 'failed', error: { type: 'provider.usage-limit', message: "You've hit your usage limit" } }],
  ])
  await assert.rejects(v2Host(f.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p' }), {
    name: 'ChildSessionFailed',
    type: 'provider.usage-limit',
    message: "the child session failed (provider.usage-limit): You've hit your usage limit",
  })
})

test('a tool spec becomes a JSON Schema tool whose result is text content, a titled answer its output', async () => {
  /** @type {unknown[]} */
  const ran = []
  const spec = {
    name: 'probe',
    description: 'd',
    args: { base: { optional: true }, locator: { optional: false } },
    run: (/** @type {unknown} */ host, /** @type {Record<string, string | undefined>} */ args, /** @type {import('./host.ts').ToolCall} */ call) => {
      ran.push([host, args])
      handed = call
      run = [...PROCESS.runs.values()][0]
      call.progress?.('half')
      return Promise.resolve({ title: 't', output: 'out' })
    },
  }
  /** @type {import('./host.ts').ToolCall | undefined} */
  let handed
  /** @type {import('./process-wide.ts').Run | undefined} */
  let run
  /** @type {any[]} */
  const said = []
  const { ctx } = fakeCtx()
  const host = v2Host(ctx)
  const def = v2Tool(ctx, host, spec, progress => said.push(progress))
  assert.deepEqual(def.input, {
    type: 'object',
    properties: { base: { type: 'string' }, locator: { type: 'string' } },
    required: ['locator'],
    additionalProperties: false,
  })
  const user = new AbortController()
  const result = await def.execute({ locator: 'x' }, { sessionID: 's', messageID: 'm', id: 'c', agent: 'build', signal: user.signal })
  assert.deepEqual(result, { content: [{ type: 'text', text: 'out' }] })
  assert.deepEqual(ran, [[host, { base: undefined, locator: 'x' }]])
  assert.ok(handed && run)
  // The whole call the tool's work is given, and the run it is known by.
  assert.deepEqual(Object.fromEntries(Object.entries(handed).map(([k, v]) => [k, typeof v === 'object' ? v.constructor.name : typeof v])), {
    sessionID: 'string',
    signal: 'AbortSignal',
    stop: 'AbortSignal',
    begun: 'function',
    identified: 'function',
    answered: 'function',
    progress: 'function',
  })
  assert.deepEqual([handed.sessionID, handed.signal?.aborted, handed.stop === run.stop.signal], ['s', false, true])
  assert.match(run.id, /^probe-[0-9a-f]{6}$/)
  assert.deepEqual([run.tool, run.sessionID, run.directory], ['probe', 's', '/repo'])
  assert.deepEqual(
    said.map(p => [p.sessionID, p.line, p.done, p.run]),
    [
      ['s', 'half · 0s', false, run.id],
      ['s', 't', true, run.id],
    ],
  )
  // The caller's own abort reaches the work of a call it still waits for.
  spec.run = async (_host, _args, call) => {
    user.abort()
    return { title: 't', output: `aborted: ${String(call.signal?.aborted)}` }
  }
  const late = await def.execute({ locator: 'x' }, { sessionID: 's', messageID: 'm', id: 'c', agent: 'build', signal: user.signal })
  assert.equal(late.content[0]?.text, 'aborted: true')
})

test('setup registers the tools, hooks the prompt, maps the events, and disposes all of it', async () => {
  const f = fakeCtx()
  /** @type {unknown[]} */
  const seen = []
  const work = {
    sessionCreated: (/** @type {unknown[]} */ ...a) => {
      seen.push(['created', ...a])
    },
    sessionDeleted: (/** @type {string} */ s) => {
      seen.push(['deleted', s])
    },
    compacted: (/** @type {string} */ s) => {
      seen.push(['compacted', s])
      return Promise.resolve()
    },
    message: (
      /** @type {string} */ s,
      /** @type {string} */ p,
      /** @type {unknown} */ a,
      /** @type {(t: string) => boolean} */ deliver,
      /** @type {boolean} */ placeable,
    ) => {
      seen.push(['message', s, p, a, deliver('craft lines'), placeable])
      return Promise.resolve()
    },
  }
  f.queue.push(
    { type: 'session.created', data: { sessionID: 'top', agent: 'review-task' } },
    { type: 'session.created', data: { sessionID: 'c', parentID: 'p', agent: 'general' } },
    { type: 'session.compaction.ended', data: { sessionID: 'p' } },
    { type: 'session.deleted', data: { sessionID: 'top' } },
  )
  const spec = { name: 'probe', description: 'd', args: {}, run: () => Promise.resolve('') }
  const dispose = await setup(f.ctx, [spec], work)
  assert.deepEqual(
    f.tools.map(t => t.name),
    ['probe', 'craft-run'],
  )
  const input = { sessionID: 'p', messageID: 'm', prompt: { text: 'review it' }, delivery: 'steer' }
  await f.hooks['prompt']?.(input)
  assert.equal(input.prompt.text, 'review it', "the human's message is left as written")
  await new Promise(resolve => setTimeout(resolve, 0))
  assert.deepEqual(seen, [
    ['created', 'top', undefined, 'review-task'],
    ['created', 'c', 'p', 'general'],
    ['compacted', 'p'],
    ['deleted', 'top'],
    ['message', 'p', 'review it', undefined, true, true],
  ])
  await dispose()
  assert.equal(f.disposed(), 3, 'the tools, the prompt hook and the context hook')
})

/** A work hook that says `lines` on every message whose prompt is "review it". @param {string} lines */
const saying = lines => ({
  sessionCreated: () => undefined,
  sessionDeleted: () => undefined,
  compacted: () => Promise.resolve(),
  message: (/** @type {string} */ _s, /** @type {string} */ p, /** @type {unknown} */ _a, /** @type {(t: string) => boolean} */ deliver) => {
    if (p === 'review it') deliver(lines)
    return Promise.resolve()
  },
})

/** A model request of `sessionID` as 2.x hands it to the `context` hook: the agent's prompt in its system text. @param {string} sessionID */
const request = sessionID => ({
  sessionID,
  agent: 'build',
  model: { providerID: 'p', id: 'm' },
  options: {},
  system: [{ type: 'text', text: 'agent prompt' }],
  messages: [],
})

/** @param {ReturnType<typeof fakeCtx>} f @param {string} sessionID @param {string} text */
async function prompt(f, sessionID, text) {
  const input = { sessionID, messageID: 'm', prompt: { text }, delivery: 'steer' }
  await f.hooks['prompt']?.(input)
  return input
}

test("the lines said on a prompt reach the session's model requests as one trailing system part, never its message", async () => {
  const f = fakeCtx()
  await setup(f.ctx, [], saying('craft: one\ncraft: two'))
  const said = await prompt(f, 's', 'review it')
  assert.equal(said.prompt.text, 'review it', 'the prompt is admitted as written')
  const first = request('s')
  await f.hooks['context']?.(first)
  assert.deepEqual(first.system, [
    { type: 'text', text: 'agent prompt' },
    { type: 'text', text: 'craft: one\ncraft: two' },
  ])
  await prompt(f, 's', 'thanks')
  const later = request('s')
  await f.hooks['context']?.(later)
  assert.deepEqual(later.system, first.system, 'a later request of the session carries the same block')
  await prompt(f, 's', 'review it')
  const again = request('s')
  await f.hooks['context']?.(again)
  assert.deepEqual(again.system, first.system, 'said again, it is still there once')
})

test("craft's own agents' requests carry no line, whatever their session was told: a task the binary runs as its own session (realm @nick/craft, node #940)", async () => {
  const f = fakeCtx()
  await setup(f.ctx, [], saying('craft: one'))
  await prompt(f, 'task', 'review it')
  for (const agent of ['review-task', 'rust-reviewer', 'rust-miri']) {
    const req = { ...request('task'), agent }
    await f.hooks['context']?.(req)
    assert.deepEqual(req, { ...request('task'), agent }, agent)
  }
  const person = request('task')
  await f.hooks['context']?.(person)
  assert.deepEqual(person.system.at(-1), { type: 'text', text: 'craft: one' }, "a person's agent is told as before")
})

test("the prompt hook names the session's agent as 2.x records it, whether or not its creation was heard; an unreadable session names none (realm @nick/craft, node #940)", async () => {
  const f = fakeCtx()
  /** @type {unknown[]} */
  const asked = []
  const work = {
    ...saying(''),
    message: (/** @type {string} */ s, /** @type {string} */ _p, /** @type {unknown} */ a) => {
      asked.push([s, a])
      return Promise.resolve()
    },
  }
  await setup(f.ctx, [], work)
  await prompt(f, 'ses_task', 'review it')
  await prompt(f, 'ses_broken', 'review it')
  await prompt(f, 'ses_person', 'review it')
  assert.deepEqual(asked, [
    ['ses_task', 'review-task'],
    ['ses_broken', undefined],
    ['ses_person', undefined],
  ])
})

test('a restarted plugin over the same home still ends a told session’s requests with its block, and the message stays clean', async () => {
  const dir = saidIn(home())
  const before = fakeCtx()
  await setup(before.ctx, [], saying('craft: one\ncraft: two'), dir)
  await prompt(before, 'ses_1', 'review it')
  const after = fakeCtx()
  await setup(after.ctx, [], saying(''), dir)
  const said = await prompt(after, 'ses_1', 'thanks')
  assert.equal(said.prompt.text, 'thanks')
  const req = request('ses_1')
  await after.hooks['context']?.(req)
  assert.deepEqual(req.system.at(-1), { type: 'text', text: 'craft: one\ncraft: two' })
  const other = request('ses_2')
  await after.hooks['context']?.(other)
  assert.deepEqual(other, request('ses_2'), 'a session never told stays untold')
})

test("a deleted session's file is gone, and a restart does not bring its lines back", async () => {
  const dir = saidIn(home())
  const f = fakeCtx()
  await setup(f.ctx, [], saying('craft: one'), dir)
  await prompt(f, 'ses_1', 'review it')
  assert.equal(fs.existsSync(path.join(dir, 'ses_1')), true)
  f.emit({ type: 'session.deleted', data: { sessionID: 'ses_1' } })
  await new Promise(resolve => setTimeout(resolve, 0))
  assert.equal(fs.existsSync(path.join(dir, 'ses_1')), false)
  const g = fakeCtx()
  await setup(g.ctx, [], saying(''), dir)
  const req = request('ses_1')
  await g.hooks['context']?.(req)
  assert.deepEqual(req, request('ses_1'))
})

test('a crafted session id writes nothing outside the directory, and the session is still told from memory', async () => {
  const root = home()
  const dir = saidIn(root)
  const f = fakeCtx()
  await setup(f.ctx, [], saying('craft: one'), dir)
  await prompt(f, '../../evil', 'review it')
  assert.deepEqual(fs.readdirSync(root), [], 'nothing on disk at all')
  const req = request('../../evil')
  await f.hooks['context']?.(req)
  assert.deepEqual(req.system.at(-1), { type: 'text', text: 'craft: one' })
})

test('an unwritable home is silent, and the session is told from memory as before', async () => {
  const root = home()
  fs.writeFileSync(path.join(root, '.craft'), 'a file where the directory should be')
  const f = fakeCtx()
  await setup(f.ctx, [], saying('craft: one'), saidIn(root))
  const said = await prompt(f, 'ses_1', 'review it')
  assert.equal(said.prompt.text, 'review it')
  const req = request('ses_1')
  await f.hooks['context']?.(req)
  assert.deepEqual(req.system.at(-1), { type: 'text', text: 'craft: one' })
})

test("the plugin's own one-shot line goes into the session's next request only, never the standing block or the file", async () => {
  const dir = saidIn(home())
  const f = fakeCtx()
  const work = {
    ...saying(''),
    message: (/** @type {string} */ _s, /** @type {string} */ p, /** @type {unknown} */ _a, /** @type {(t: string, once?: boolean) => boolean} */ deliver) => {
      if (p === 'review it') deliver('craft: sticky')
      if (p === 'broken') deliver('craft: tell the user: x.', true)
      return Promise.resolve()
    },
  }
  await setup(f.ctx, [], work, dir)
  await prompt(f, 'ses_1', 'review it')
  await prompt(f, 'ses_1', 'broken')
  const next = request('ses_1')
  await f.hooks['context']?.(next)
  assert.deepEqual(next.system.slice(1), [
    { type: 'text', text: 'craft: sticky' },
    { type: 'text', text: 'craft: tell the user: x.' },
  ])
  const later = request('ses_1')
  await f.hooks['context']?.(later)
  assert.deepEqual(later.system.slice(1), [{ type: 'text', text: 'craft: sticky' }], 'the one-shot line is gone')
  assert.equal(fs.readFileSync(path.join(dir, 'ses_1'), 'utf8'), 'craft: sticky\n')
  await prompt(f, 'ses_2', 'broken')
  const alone = request('ses_2')
  await f.hooks['context']?.(alone)
  assert.deepEqual(alone.system.slice(1), [{ type: 'text', text: 'craft: tell the user: x.' }], 'with no standing block it goes alone')
  assert.equal(fs.existsSync(path.join(dir, 'ses_2')), false)
})

test("records that cannot be kept on disk are told to the model once, as the plugin's own one-shot line", async () => {
  const root = home()
  fs.mkdirSync(path.join(root, '.craft'), { mode: 0o700 })
  fs.mkdirSync(path.join(root, 'elsewhere'), { mode: 0o700 })
  fs.symlinkSync(path.join(root, 'elsewhere'), saidIn(root))
  const f = fakeCtx()
  await setup(f.ctx, [], saying('craft: one'), saidIn(root))
  // A session deleted first spends nothing: the line still reaches the session that lives on.
  f.emit({ type: 'session.deleted', data: { sessionID: 'ses_gone' } })
  await new Promise(resolve => setTimeout(resolve, 0))
  const said = await prompt(f, 'ses_1', 'review it')
  assert.equal(said.prompt.text, 'review it')
  const first = request('ses_1')
  await f.hooks['context']?.(first)
  assert.deepEqual(first.system[1], { type: 'text', text: 'craft: one' }, 'told from memory')
  assert.equal(first.system.length, 3)
  assert.ok(first.system[2]?.text.startsWith('craft: tell the user: '), first.system[2]?.text)
  assert.ok(first.system[2]?.text.includes(saidIn(root)))
  const next = request('ses_1')
  await f.hooks['context']?.(next)
  assert.deepEqual(next.system.slice(1), [{ type: 'text', text: 'craft: one' }], 'once')
  assert.deepEqual(fs.readdirSync(path.join(root, 'elsewhere')), [], 'nothing written where the link points')
})

test("another session's requests carry nothing, and a deleted session's lines are gone", async () => {
  const f = fakeCtx()
  await setup(f.ctx, [], saying('craft: one'))
  await prompt(f, 's', 'review it')
  const other = request('t')
  await f.hooks['context']?.(other)
  assert.deepEqual(other, request('t'), 'the other session is left as it came')
  f.emit({ type: 'session.deleted', data: { sessionID: 's' } })
  await new Promise(resolve => setTimeout(resolve, 0))
  const after = request('s')
  await f.hooks['context']?.(after)
  assert.deepEqual(after, request('s'), 'nothing is kept for a deleted session')
})

test('a work hook that fails leaves the prompt and the request untouched, and the host never hears the failure', async () => {
  const f = fakeCtx()
  const failing = { ...saying(''), message: () => Promise.reject(new Error('boom')) }
  await setup(f.ctx, [], failing)
  const said = await prompt(f, 's', 'review it')
  assert.equal(said.prompt.text, 'review it')
  const req = request('s')
  await f.hooks['context']?.(req)
  assert.deepEqual(req, request('s'))
  const thrown = {
    ...saying(''),
    message: () => {
      throw new Error('sync boom')
    },
  }
  const g = fakeCtx()
  await setup(g.ctx, [], thrown)
  await prompt(g, 's', 'review it')
})

test("a compaction leaves the session's block in place", async () => {
  const f = fakeCtx()
  /** @type {string[]} */
  const compacted = []
  await setup(f.ctx, [], {
    ...saying('craft: one'),
    compacted: (/** @type {string} */ s) => {
      compacted.push(s)
      return Promise.resolve()
    },
  })
  await prompt(f, 's', 'review it')
  f.emit({ type: 'session.compaction.ended', data: { sessionID: 's' } })
  await new Promise(resolve => setTimeout(resolve, 0))
  assert.deepEqual(compacted, ['s'], 'the compaction reached the work hook')
  const after = request('s')
  await f.hooks['context']?.(after)
  assert.deepEqual(after.system.at(-1), { type: 'text', text: 'craft: one' })
})

test('a 2.x that refuses the context hook asks the binary as for a message with no part, and its prompt stays as written', async () => {
  const f = fakeCtx()
  const hook = f.ctx.session.hook.bind(f.ctx.session)
  f.ctx.session.hook = /** @type {any} */ (
    (/** @type {string} */ name, /** @type {any} */ cb) =>
      name === 'context' ? Promise.reject(new Error('no context hook')) : hook(/** @type {any} */ (name), cb)
  )
  /** @type {unknown[]} */
  const asked = []
  const work = {
    ...saying(''),
    message: (/** @type {string} */ s, /** @type {string} */ p, /** @type {unknown} */ _a, /** @type {unknown} */ _d, /** @type {boolean} */ placeable) => {
      asked.push([s, p, placeable])
      return Promise.resolve()
    },
  }
  await setup(f.ctx, [], work)
  const said = await prompt(f, 's', 'review it')
  assert.equal(said.prompt.text, 'review it')
  assert.deepEqual(asked, [['s', 'review it', false]])
})

test('a subscription that throws lets go of both hooks, and the tools stay', async () => {
  const f = fakeCtx()
  f.ctx.event.subscribe = () => {
    throw new Error('no events')
  }
  const spec = { name: 'probe', description: 'd', args: {}, run: () => Promise.resolve('') }
  await setup(f.ctx, [spec], saying('craft: one'))
  assert.deepEqual(
    f.tools.map(t => t.name),
    ['probe', 'craft-run'],
  )
  assert.equal(f.disposed(), 2, 'the context and the prompt hooks')
})

test("a hook whose release fails holds back none of the work hook's other releases", async () => {
  const f = fakeCtx()
  const hook = f.ctx.session.hook.bind(f.ctx.session)
  f.ctx.session.hook = /** @type {any} */ (
    async (/** @type {string} */ name, /** @type {any} */ cb) => {
      const reg = await hook(/** @type {any} */ (name), cb)
      return name === 'context' ? { dispose: () => Promise.reject(new Error('stuck')) } : reg
    }
  )
  const dispose = await setup(f.ctx, [], saying('craft: one'))
  await assert.rejects(dispose(), /stuck/)
  assert.equal(f.disposed(), 2, 'the tools and the prompt hook, after the context hook failed')
  assert.equal(f.closed(), 1, 'and the event stream is closed')
})

test("a tool registration whose release fails holds back none of the work hook's releases", async () => {
  const f = fakeCtx()
  const transform = f.ctx.tool.transform.bind(f.ctx.tool)
  f.ctx.tool.transform = /** @type {any} */ (
    async (/** @type {any} */ edit) => {
      await transform(edit)
      return { dispose: () => Promise.reject(new Error('stuck')) }
    }
  )
  const dispose = await setup(f.ctx, [], saying('craft: one'))
  await assert.rejects(dispose(), /stuck/)
  assert.equal(f.disposed(), 2, 'the context and the prompt hooks')
  assert.equal(f.closed(), 1, 'and the event stream is closed')
})

test('a 2.x whose context hook throws as it is asked still runs the prompt hook, with nowhere to put the lines', async () => {
  const f = fakeCtx()
  const hook = f.ctx.session.hook.bind(f.ctx.session)
  f.ctx.session.hook = /** @type {any} */ (
    (/** @type {string} */ name, /** @type {any} */ cb) => {
      if (name === 'context') throw new Error('no context hook')
      return hook(/** @type {any} */ (name), cb)
    }
  )
  /** @type {unknown[]} */
  const asked = []
  const dispose = await setup(f.ctx, [], {
    ...saying(''),
    message: (/** @type {string} */ s, /** @type {string} */ _p, /** @type {unknown} */ _a, /** @type {unknown} */ _d, /** @type {boolean} */ placeable) => {
      asked.push([s, placeable])
      return Promise.resolve()
    },
  })
  await prompt(f, 's', 'review it')
  assert.deepEqual(asked, [['s', false]])
  await dispose()
  assert.equal(f.disposed(), 2, 'the tools and the prompt hook: there is no context hook to release')
  assert.equal(f.closed(), 1)
})

test('a 2.x that refuses the prompt hook keeps the tools, and the context hook it took is let go', async () => {
  const f = fakeCtx()
  const hook = f.ctx.session.hook.bind(f.ctx.session)
  f.ctx.session.hook = /** @type {any} */ (
    (/** @type {string} */ name, /** @type {any} */ cb) =>
      name === 'prompt' ? Promise.reject(new Error('no prompt hook')) : hook(/** @type {any} */ (name), cb)
  )
  const spec = { name: 'probe', description: 'd', args: {}, run: () => Promise.resolve('') }
  const dispose = await setup(f.ctx, [spec], saying('craft: one'))
  assert.deepEqual(
    f.tools.map(t => t.name),
    ['probe', 'craft-run'],
  )
  assert.equal(f.disposed(), 1, 'the context hook is disposed at once')
  await dispose()
  assert.equal(f.disposed(), 2, 'then only the tools')
})

test('a request whose system text is not a list, or cannot be added to, is left as it came and the host hears nothing', async () => {
  const f = fakeCtx()
  await setup(f.ctx, [], saying('craft: one'))
  await prompt(f, 's', 'review it')
  const bare = { sessionID: 's', agent: 'build', model: { providerID: 'p', id: 'm' }, options: {} }
  await f.hooks['context']?.(bare)
  assert.deepEqual(bare, { sessionID: 's', agent: 'build', model: { providerID: 'p', id: 'm' }, options: {} })
  const frozen = { ...request('s'), system: Object.freeze([{ type: 'text', text: 'agent prompt' }]) }
  await f.hooks['context']?.(frozen)
  assert.deepEqual(frozen.system, [{ type: 'text', text: 'agent prompt' }])
})

test('a deadline interrupts the session and stops the polling', async () => {
  const f = fakeCtx([[{ type: 'user' }], [{ type: 'user' }], [{ type: 'user' }]])
  const stop = new AbortController()
  const ctx = f.ctx
  const wait = ctx.session.wait.bind(ctx.session)
  ctx.session.wait = async input => {
    await wait(input)
    stop.abort()
  }
  await assert.rejects(v2Host(ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', signal: stop.signal }), /stopped at its deadline/)
  assert.deepEqual(f.sent.filter(e => Array.isArray(e) && e[0] === 'wait').length, 1, 'no read after the abort')
  assert.deepEqual(f.sent.at(-1), ['interrupt', { sessionID: 'ses_1' }])
})

test('the review, the triage and the audit register on the 2.x entry and run on the binary', async () => {
  const f = fakeCtx()
  await setup(f.ctx, TOOLS, { sessionCreated: () => {}, sessionDeleted: () => {}, compacted: async () => {}, message: async () => {} })
  assert.deepEqual(
    f.tools.map(t => t.name),
    ['triage-findings', 'audit', 'review', 'craft-run'],
  )
  for (const name of ['review', 'triage-findings', 'audit'])
    assert.match(
      f.tools.find(t => t.name === name)?.description ?? '',
      /each task runs as a child session of this session/,
      `${name} runs child sessions, not opencode run`,
    )
  assert.equal(f.sent.filter(s => /** @type {unknown[]} */ (s)[0] === 'create').length, 0)
})

test('the polling leaves no abort listener behind, however many reads it takes', async () => {
  const f = fakeCtx([[{ type: 'user' }], [{ type: 'user' }], [{ type: 'user' }], answered('done')])
  const stop = new AbortController()
  let live = 0
  let most = 0
  const add = stop.signal.addEventListener.bind(stop.signal)
  const remove = stop.signal.removeEventListener.bind(stop.signal)
  stop.signal.addEventListener = (/** @type {any[]} */ ...a) => {
    most = Math.max(most, ++live)
    add(.../** @type {[any, any, any]} */ (a))
  }
  stop.signal.removeEventListener = (/** @type {any[]} */ ...a) => {
    live--
    remove(.../** @type {[any, any]} */ (a))
  }
  assert.equal(await v2Host(f.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', signal: stop.signal }), 'done')
  assert.equal(live, 0)
  assert.ok(most <= 2, `at most the session's stop and one poll's listener at once, saw ${most}`)
})

test('a wait that never returns does not hold the polling past the abort', async () => {
  const f = fakeCtx()
  const stop = new AbortController()
  f.ctx.session.wait = () => {
    setTimeout(() => stop.abort(), 5)
    return new Promise(() => {})
  }
  await assert.rejects(v2Host(f.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', signal: stop.signal }), /stopped at its deadline/)
  assert.deepEqual(f.sent.at(-1), ['interrupt', { sessionID: 'ses_1' }])
})

test("setup carries a tool's progress to the craft.review channel and disposes it", async () => {
  const f = fakeCtx()
  /** @type {unknown[]} */
  const emitted = []
  let rpcDisposed = 0
  Object.assign(f.ctx, {
    rpc: {
      register: async () => ({
        dispose: async () => {
          rpcDisposed++
        },
        events: { emit: async (/** @type {string} */ name, /** @type {unknown} */ data) => emitted.push([name, data]) },
      }),
    },
  })
  const spec = {
    name: 'review',
    description: 'd',
    args: {},
    run: async (/** @type {unknown} */ _h, /** @type {unknown} */ _a, /** @type {import('./host.ts').ToolCall} */ call) => {
      call.progress?.('half')
      return { title: 'craft review: Approve', output: 'out' }
    },
  }
  const work = { sessionCreated: () => {}, sessionDeleted: () => {}, compacted: async () => {}, message: async () => {} }
  const dispose = await setup(f.ctx, [spec], work)
  const signal = new AbortController().signal
  await f.tools[0].execute({}, { sessionID: 's', messageID: 'm', id: 'c', agent: 'build', signal })
  await new Promise(resolve => setTimeout(resolve, 0))
  const run = /** @type {any} */ (emitted)[0][1].run
  assert.deepEqual(emitted, [
    ['progress', { sessionID: 's', line: 'half · 0s', done: false, run }],
    ['progress', { sessionID: 's', line: 'craft review: Approve', done: true, run }],
  ])
  assert.match(run, /^review-[0-9a-f]{6}$/)
  await dispose()
  assert.equal(rpcDisposed, 1)
})

test('setup says progress on its own channel from then on, and reports what an earlier server left in its directory', async () => {
  const f = fakeCtx()
  /** @type {any[]} */
  const sent = []
  const left = { id: 'review-1', tool: 'review', sessionID: 'ses_old', directory: '/repo', messageID: 'msg_1', startedAt: 0, pid: 2 ** 30, processStart: '' }
  const kept = new Map([['run:review-1', left]])
  f.ctx.session.synthetic = async m => sent.push(m)
  f.ctx.storage = {
    get: async k => kept.get(k),
    set: async () => undefined,
    remove: async k => kept.delete(k),
    scan: async () => ({ entries: [...kept].map(([key, value]) => ({ key, value })) }),
  }
  const channel = { say: () => undefined, dispose: async () => undefined }
  const work = { sessionCreated: () => {}, sessionDeleted: () => {}, compacted: async () => {}, message: async () => {} }
  await v2Setup(f.ctx, [], work, channel, saidIn(home()))
  await vi.waitFor(() => assert.equal(kept.size, 0))
  assert.deepEqual(
    sent.map(m => [m.sessionID, m.id]),
    [['ses_old', 'msg_1lost']],
  )
  assert.equal(PROCESS.says.get('/repo'), channel.say)
})

test('a storage that cannot be scanned is logged and costs the setup nothing', async () => {
  const f = fakeCtx()
  const work = { sessionCreated: () => {}, sessionDeleted: () => {}, compacted: async () => {}, message: async () => {} }
  f.ctx.session.synthetic = async () => assert.fail('nothing to report')
  const gone = async () => undefined
  f.ctx.storage = { get: gone, set: gone, remove: gone, scan: () => Promise.reject(new Error('database is locked')) }
  const log = vi.spyOn(console, 'error').mockImplementation(() => undefined)
  try {
    const dispose = await setup(f.ctx, [], work)
    await vi.waitFor(() => assert.equal(log.mock.calls.length, 1))
    assert.deepEqual(log.mock.calls, [['craft: the runs an earlier server left could not be reported: database is locked']])
    assert.deepEqual(
      f.tools.map(t => t.name),
      ['craft-run'],
    )
    await dispose()
  } finally {
    log.mockRestore()
  }
})

test("setup's own progress channel is released though another release fails, and a shared one is left to its owner", async () => {
  const withRpc = () => {
    const f = fakeCtx()
    let rpcDisposed = 0
    Object.assign(f.ctx, {
      rpc: {
        register: async () => ({
          dispose: async () => {
            rpcDisposed++
          },
          events: { emit: async () => undefined },
        }),
      },
    })
    const transform = f.ctx.tool.transform.bind(f.ctx.tool)
    f.ctx.tool.transform = /** @type {any} */ (
      async (/** @type {any} */ edit) => {
        await transform(edit)
        return { dispose: () => Promise.reject(new Error('stuck')) }
      }
    )
    return { f, rpcDisposed: () => rpcDisposed }
  }
  const work = { sessionCreated: () => {}, sessionDeleted: () => {}, compacted: async () => {}, message: async () => {} }
  const own = withRpc()
  await assert.rejects((await setup(own.f.ctx, [], work))(), /stuck/)
  assert.equal(own.rpcDisposed(), 1, 'its own channel, after the tools failed to release')
  const shared = withRpc()
  let sharedDisposed = 0
  const channel = {
    say: () => undefined,
    dispose: async () => {
      sharedDisposed++
    },
  }
  const dir = home()
  const dispose = await v2Setup(shared.f.ctx, [], work, /** @type {any} */ (channel), saidIn(dir))
  await assert.rejects(dispose(), /stuck/)
  assert.equal(sharedDisposed, 0, "a shared channel is its owner's to release")
})

test('a child that broke after its session was made is interrupted before the error reaches the caller', async () => {
  const f = fakeCtx()
  f.ctx.session.context = () => Promise.reject(new Error('context unreadable'))
  await assert.rejects(v2Host(f.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p' }), /context unreadable/)
  assert.deepEqual(f.sent.at(-1), ['interrupt', { sessionID: 'ses_1' }])
  const failed = fakeCtx([[{ type: 'user' }, { type: 'idle', outcome: 'failed', error: { type: 'x', message: 'y' } }]])
  await assert.rejects(v2Host(failed.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p' }), ChildSessionFailed)
  assert.equal(
    failed.sent.some(e => /** @type {unknown[]} */ (e)[0] === 'interrupt'),
    false,
    'a loop that ended failed needs no stop',
  )
})

test('a stop OpenCode fails or does not confirm in time is logged, and the error still reaches the caller', async () => {
  /** @type {string[]} */
  const logged = []
  const log = (/** @type {string} */ l) => logged.push(l)
  const refused = fakeCtx()
  refused.ctx.session.context = () => Promise.reject(new Error('context unreadable'))
  refused.ctx.session.interrupt = () => Promise.reject(new Error('no such session'))
  await assert.rejects(v2Host(refused.ctx, 0, { log }).runChild({ title: 't', agent: '', prompt: 'p' }), /context unreadable/)
  assert.deepEqual(logged, ['craft: child session ses_1 could not be stopped (no such session); it may still be running'])
  const silent = fakeCtx()
  silent.ctx.session.context = () => Promise.reject(new Error('context unreadable'))
  silent.ctx.session.interrupt = () => new Promise(() => {})
  await assert.rejects(v2Host(silent.ctx, 0, { log, interruptMs: 5 }).runChild({ title: 't', agent: '', prompt: 'p' }), /context unreadable/)
  assert.equal(logged[1], 'craft: child session ses_1 did not confirm its stop within 5 ms; it may still be running')
})

test('polling given up after its last read stops the session before it returns nothing', async () => {
  const f = fakeCtx([[{ type: 'user' }], [{ type: 'user' }]])
  /** @type {unknown[]} */
  const spent = []
  assert.equal(await v2Host(f.ctx, 0, { maxPolls: 2 }).runChild({ title: 't', agent: '', prompt: 'p', onSpend: s => spent.push(s) }), '')
  assert.deepEqual(f.sent.at(-1), ['interrupt', { sessionID: 'ses_1' }])
  assert.deepEqual(spent, [], 'a loop never seen to end said no spend')
})

test("once a reply is read, the session's totals say what the loop spent; a failed loop or an unreadable session says none", async () => {
  // The totals as opencode 2.4.3's `session.get` answers them (child-spend.ts).
  const totals = { id: 'ses_1', tokens: { input: 2, output: 3, reasoning: 1, cache: { read: 4, write: 5 } }, cost: 0.5 }
  const f = fakeCtx([[{ type: 'user' }], answered('done')])
  /** @type {string[]} */
  const got = []
  f.ctx.session.get = (/** @type {{ sessionID: string }} */ { sessionID }) => {
    got.push(sessionID)
    return Promise.resolve(totals)
  }
  /** @type {unknown[]} */
  const spent = []
  assert.equal(await v2Host(f.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', onSpend: s => spent.push(s) }), 'done')
  assert.deepEqual(spent, [{ tokens: { input: 2, output: 4, cache_read: 4, cache_write: 5 }, cost_usd: 0.5 }], 'said once, after the loop ended')
  assert.deepEqual(got, ['ses_1'])

  const failed = fakeCtx([[{ type: 'idle', outcome: 'failed', error: { type: 'provider.x', message: 'm' } }]])
  failed.ctx.session.get = () => Promise.resolve(totals)
  /** @type {unknown[]} */
  const none = []
  await assert.rejects(v2Host(failed.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', onSpend: s => none.push(s) }), ChildSessionFailed)
  assert.deepEqual(none, [])

  const unreadable = fakeCtx([answered('done')])
  unreadable.ctx.session.get = () => Promise.reject(new Error('no session'))
  /** @type {unknown[]} */
  const unknown = []
  assert.equal(await v2Host(unreadable.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', onSpend: s => unknown.push(s) }), 'done', 'the reply stands')
  const thrown = fakeCtx([answered('done')])
  thrown.ctx.session.get = () => {
    throw new Error('no session')
  }
  assert.equal(await v2Host(thrown.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', onSpend: s => unknown.push(s) }), 'done', 'a throw too')
  const hung = fakeCtx([answered('done')])
  const stop = new AbortController()
  hung.ctx.session.get = () => {
    stop.abort()
    return new Promise(() => {})
  }
  assert.equal(
    await v2Host(hung.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', signal: stop.signal, onSpend: s => unknown.push(s) }),
    'done',
    'a session read that never settles holds the reply no longer than the task is awaited',
  )
  // Given up while the context was read: the session read that follows is not waited for at all.
  const late = fakeCtx([answered('done')])
  const gone = new AbortController()
  const context = late.ctx.session.context.bind(late.ctx.session)
  late.ctx.session.context = input => {
    gone.abort()
    return context(input)
  }
  late.ctx.session.get = () => new Promise(() => {})
  assert.equal(await v2Host(late.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', signal: gone.signal, onSpend: s => unknown.push(s) }), 'done')
  assert.deepEqual(unknown, [UNKNOWN_SPEND, UNKNOWN_SPEND, UNKNOWN_SPEND, UNKNOWN_SPEND])
})

const UNKNOWN_SPEND = { tokens: null, cost_usd: null }

test('a session read the abort left unraced fails quietly, never an unhandled rejection in the host', async () => {
  /** @type {unknown[]} */
  const unhandled = []
  const hear = (/** @type {unknown} */ reason) => {
    unhandled.push(reason)
  }
  process.on('unhandledRejection', hear)
  try {
    const late = fakeCtx([answered('done')])
    const gone = new AbortController()
    const context = late.ctx.session.context.bind(late.ctx.session)
    late.ctx.session.context = input => {
      gone.abort()
      return context(input)
    }
    late.ctx.session.get = () => Promise.reject(new Error('no session'))
    /** @type {unknown[]} */
    const spent = []
    const reply = await v2Host(late.ctx, 0).runChild({ title: 't', agent: '', prompt: 'p', signal: gone.signal, onSpend: s => spent.push(s) })
    assert.equal(reply, 'done')
    await new Promise(resolve => setTimeout(resolve, 20))
    assert.deepEqual(spent, [UNKNOWN_SPEND])
    assert.deepEqual(unhandled, [])
  } finally {
    process.off('unhandledRejection', hear)
  }
})

test("a child's own context requests reach onIdentity while it runs, and the hook is let go when it ends", async () => {
  const f = fakeCtx([answered('done')])
  const session = f.ctx.session
  const prompt = session.prompt.bind(session)
  session.prompt = async (/** @type {any} */ input) => {
    await f.hooks['context']?.({ sessionID: 'ses_other', model: { providerID: 'host', id: 'wrong' }, agent: 'build' })
    await f.hooks['context']?.({ sessionID: 'ses_1', model: { providerID: 'host', id: 'actual' }, agent: 'reader' })
    return prompt(input)
  }
  /** @type {unknown[]} */
  const heard = []
  const text = await v2Host(f.ctx, 0).runChild({ title: 't', agent: 'review-task', prompt: 'p', onIdentity: i => heard.push(i) })
  assert.equal(text, 'done')
  assert.deepEqual(heard, [{ actual_agent: 'reader', actual_models: ['host/actual'], identity_source: 'opencode context request' }])
  assert.equal(f.disposed(), 1, 'the per-child context hook is disposed once the child ends')
})

test('v2Host.models() reads ctx.model.list() as ModelRefs, filters malformed entries, and degrades to [] when ctx.model is absent', async () => {
  const withoutModel = fakeCtx()
  assert.deepEqual(await v2Host(withoutModel.ctx, 0).models?.(), [])
  const withModel = fakeCtx()
  withModel.ctx.model = {
    list: () =>
      Promise.resolve({
        data: /** @type {any} */ ([
          { providerID: 'meridian', id: 'claude-opus-5-5' },
          null,
          undefined,
          'not-an-object',
          { providerID: 'meridian' },
          { id: 'claude-haiku-5-5' },
          { providerID: 42, id: 'claude-haiku-5-5' },
          { providerID: '', id: 'claude-haiku-5-5' },
          { providerID: 'meridian', id: '' },
          { providerID: 'meridian', id: 'claude-sonnet-5-5' },
        ]),
      }),
  }
  assert.deepEqual(await v2Host(withModel.ctx, 0).models?.(), [
    { providerID: 'meridian', modelID: 'claude-opus-5-5' },
    { providerID: 'meridian', modelID: 'claude-sonnet-5-5' },
  ])
  const badShape = fakeCtx()
  badShape.ctx.model = {
    list: () => Promise.resolve(/** @type {any} */ ({ data: null })),
  }
  assert.deepEqual(await v2Host(badShape.ctx, 0).models?.(), [])
})
