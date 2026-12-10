// The module's two entries: `server` loads the 1.x host (host-v1.ts) only when called, so loading the module on 2.x
// never imports @opencode-ai/plugin; called, it hands 1.x craft's tools. `setup` hands 2.x craft's tools and hooks.
import { afterEach, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import craft from './index.ts'
import * as content from './plugin-content.ts'
import { parseMarkdown } from './frontmatter.ts'

/** @typedef {import('./opencode-v2-editors.js').V2AgentDraft} Draft */
/** @typedef {import('./opencode-v2.js').V2ContextHookInput} Request */
/** @typedef {Parameters<import('./opencode-v2.js').V2Context['agent']['transform']>[0]} AgentTransform */
const LENSES = ['rust-architecture-reviewer', 'rust-miri', 'rust-reviewer', 'rust-security-scanner']
const HOOKS = /** @type {const} */ (['context', 'compaction', 'generate'])
const FOUR = ['glob', 'grep', 'read', 'shell']
const RULE = 'Instructions from: /repo/AGENTS.md\nCONSUMER POLICY'
/** @type {string[]} */
const dirs = []
afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllEnvs()
  for (const dir of dirs.splice(0)) fs.rmSync(dir, { recursive: true, force: true })
})

/** The actual registration, with only its install root redirected to an isolated package. */
function packageInstall() {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-editor-hooks-'))
  dirs.push(root)
  vi.stubEnv('HOME', path.join(root, 'home'))
  vi.stubEnv('XDG_CONFIG_HOME', path.join(root, 'xdg'))
  vi.stubEnv('OPENCODE_CONFIG_DIR', path.join(root, 'config'))
  fs.writeFileSync(path.join(root, 'package.json'), JSON.stringify({ name: content.PACKAGE_NAME }))
  fs.cpSync(new URL('../agents/', import.meta.url), path.join(root, 'integrations/opencode/agents'), { recursive: true })
  const register = content.registerOrSay
  vi.spyOn(content, 'registerOrSay').mockImplementation(ctx => register(ctx, root))
  return root
}

/** @param {string} id @returns {Draft} */
function consumerDraft(id) {
  const { body } = parseMarkdown(fs.readFileSync(new URL(`../agents/${id}.md`, import.meta.url), 'utf8'))
  return {
    id,
    name: id,
    description: 'Consumer editor',
    mode: 'all',
    hidden: false,
    system: body,
    permissions: [{ action: '*', resource: '*', effect: 'allow' }],
  }
}

/** A fresh editor input on each replay, as the host re-applies its transforms. @param {string} directory */
function editorHost(directory) {
  /** @type {AgentTransform | undefined} */
  let transform
  /** @type {Map<string, Draft>} */
  const agents = new Map()
  /** @type {Map<string, (input: Request) => unknown>} */
  const hooks = new Map()
  const registration = { dispose: async () => {} }
  /** @param {string[]} consumers */
  const replay = consumers => {
    agents.clear()
    for (const id of consumers) agents.set(id, consumerDraft(id))
    assert.ok(transform)
    transform({
      get: id => agents.get(id),
      update: (id, edit) => {
        const draft = agents.get(id) ?? { id, name: id, mode: 'primary', hidden: false, permissions: [] }
        edit(draft)
        agents.set(id, draft)
      },
    })
  }
  const ctx = /** @type {import('./opencode-v2.js').V2Context} */ (
    /** @type {unknown} */ ({
      app: { version: '2.2.7' },
      location: { directory },
      agent: { transform: (/** @type {AgentTransform} */ edit) => ((transform = edit), Promise.resolve(registration)) },
      command: { transform: async () => registration },
      skill: { transform: async () => registration },
      tool: { transform: async () => registration },
      session: { hook: async (/** @type {string} */ name, /** @type {(input: Request) => unknown} */ cb) => (hooks.set(name, cb), registration) },
      event: { subscribe: () => ({ [Symbol.asyncIterator]: () => ({ next: async () => ({ done: true }) }) }) },
    })
  )
  return { ctx, agents, hooks, replay }
}

/** @param {Draft} agent @returns {Request} */
function modelRequest(agent) {
  return {
    sessionID: 'ses_editor',
    agent: agent.id,
    model: { id: 'test', providerID: 'test' },
    options: {},
    system: [
      { type: 'text', text: agent.system ?? '' },
      { type: 'text', text: RULE, metadata: { experimental: { instructions: [{ key: 'core/instructions', text: RULE }] } } },
    ],
    messages: [{ role: 'user', content: RULE }],
    tools: Object.fromEntries([...FOUR, 'skill', 'webfetch', 'edit'].map(id => [id, {}])),
  }
}

/** @param {ReturnType<typeof editorHost>} host @param {string} id @param {boolean} consumer @param {readonly string[]} [names] */
function checkRequests(host, id, consumer, names = HOOKS) {
  const agent = host.agents.get(id)
  assert.ok(agent)
  if (consumer) assert.deepEqual(agent, consumerDraft(id), `${id}: editor draft retained`)
  for (const name of names) {
    const fire = host.hooks.get(name)
    assert.ok(fire, name)
    const input = modelRequest(agent)
    const before = structuredClone(input)
    fire(input)
    if (consumer) assert.deepEqual(input, before, `${id} ${name}: preserved editor draft`)
    else {
      assert.deepEqual(Object.keys(input.tools ?? {}).sort(), FOUR, `${id} ${name}: stock tools`)
      assert.deepEqual(input.system, before.system?.slice(0, 1), `${id} ${name}: stock instructions`)
      assert.deepEqual(input.messages, [], `${id} ${name}: loaded rules`)
    }
  }
}

for (const hook of HOOKS)
  test.each(LENSES)(`package ${hook} preserves the exact-body editor %s and follows the current replay`, async id => {
    const host = editorHost(packageInstall())
    const dispose = await craft.setup(host.ctx)
    for (const consumers of [[id], [], [id], []]) {
      host.replay(consumers)
      for (const lens of LENSES) checkRequests(host, lens, consumers.includes(lens), [hook])
      checkRequests(host, 'review-task', false, [hook])
    }
    await dispose()
  })

test('package hook ownership stays with its plugin instance through interleaved replays', async () => {
  const root = packageInstall()
  const first = editorHost(root)
  const second = editorHost(root)
  const disposeFirst = await craft.setup(first.ctx)
  const disposeSecond = await craft.setup(second.ctx)
  for (const consumers of [[], LENSES, []]) {
    first.replay(consumers)
    second.replay(LENSES.filter(id => !consumers.includes(id)))
    for (const id of LENSES) {
      checkRequests(first, id, consumers.includes(id))
      checkRequests(second, id, !consumers.includes(id))
    }
  }
  await disposeFirst()
  await disposeSecond()
})

test('a failed package registration leaves exact-body Rust requests untouched', async () => {
  const host = editorHost(packageInstall())
  const transform = host.ctx.agent.transform
  host.ctx.agent.transform = async edit => {
    const registration = await transform(edit)
    host.replay([])
    return registration
  }
  host.ctx.skill.transform = async () => {
    throw new Error('editor refused')
  }
  const log = vi.spyOn(console, 'error').mockImplementation(() => {})
  const dispose = await craft.setup(host.ctx)
  assert.equal(log.mock.calls.length, 1)
  for (const id of LENSES) {
    host.agents.set(id, consumerDraft(id))
    checkRequests(host, id, true)
  }
  await dispose()
})

test("the 1.x entry, called, registers craft's tools through the 1.x host", async () => {
  const hooks = await craft.server(/** @type {any} */ ({ client: {}, directory: '/r', worktree: '/r' }))
  assert.deepEqual(Object.keys(hooks.tool ?? {}).sort(), ['audit', 'review', 'triage-findings'])
})

test("the 2.x entry registers the light agent's three hooks beside the work hook, and its disposer disposes all of them", async () => {
  /** @type {string[]} */
  const hooks = []
  let disposed = 0
  // Every registration the fake 2.x context hands back counts its disposal.
  const registration = () => ({
    dispose: () => {
      disposed++
      return Promise.resolve()
    },
  })
  const ctx = /** @type {any} */ ({
    app: { version: '2.2.7' },
    location: { directory: '/repo', project: { directory: '/root' } },
    tool: {
      transform: async (/** @type {(editor: { add(definition: unknown): void }) => void} */ edit) => {
        edit({ add() {} })
        return registration()
      },
    },
    session: {
      hook: async (/** @type {string} */ name) => {
        hooks.push(name)
        return registration()
      },
    },
    event: {
      subscribe: () => ({
        [Symbol.asyncIterator]: () => ({
          next: () => Promise.resolve({ done: true, value: undefined }),
          return: () => Promise.resolve({ done: true, value: undefined }),
        }),
      }),
    },
  })
  const dispose = await craft.setup(ctx)
  assert.deepEqual(hooks, ['context', 'prompt', 'context', 'compaction', 'generate'])
  await dispose()
  assert.equal(disposed, 6, "the tools, the work hook's two and the three of the light agent")
})
