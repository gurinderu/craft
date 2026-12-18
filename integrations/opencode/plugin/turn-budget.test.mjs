// Per-task turn soft/hard budget for `review-task` sessions (turn-budget.ts + light-agent.ts):
// under soft cap -> untouched; at soft cap -> wrap-up nudge without stripping tools; at hard cap -> tools stripped +
// final-answer instruction; non-review-task sessions and non-context hooks -> untouched.
import { afterEach, beforeEach, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { SESSION_TITLES } from './child-run.ts'
import { parseMarkdown } from './frontmatter.ts'
import { hookLightAgent, lighten } from './light-agent.ts'
import { RECALL_AGENT, TASK_AGENT } from './review-children.ts'
import { applyTurnBudget } from './turn-budget.ts'

/** @typedef {import('./opencode-v2.js').V2ContextHookInput} Request */

const AGENTS_DIR = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'agents')
const TOOL = { description: 'a tool', input: { type: 'object' } }

/** Read one shipped agent's body. @param {string} id */
function shippedBody(id) {
  return parseMarkdown(fs.readFileSync(path.join(AGENTS_DIR, `${id}.md`), 'utf8')).body
}

/** Build `n` completed assistant turns interleaved with tool results after an initial user prompt. @param {number} n */
function messagesWithTurns(n) {
  /** @type {import('./opencode-v2.js').V2ModelMessage[]} */
  const list = [{ role: 'user', content: [{ type: 'text', text: 'Review the diff.' }] }]
  for (let i = 0; i < n; i++) {
    list.push({ role: 'assistant', content: [{ type: 'text', text: `step ${i}` }] })
    list.push({ role: 'tool', content: [{ type: 'text', text: `result ${i}` }] })
  }
  return list
}

/** Build a realistic outgoing model request for `agent` at `turns` assistant turns. @param {string} agent @param {number} turns @param {string} [sessionID] @returns {Request} */
function makeRequest(agent, turns, sessionID = 'ses_budget') {
  const prompt = fs.existsSync(path.join(AGENTS_DIR, `${agent}.md`)) ? shippedBody(agent) : 'A user agent.'
  return {
    sessionID,
    agent,
    model: { id: 'claude-sonnet-5-5', providerID: 'meridian' },
    options: { maxTokens: 32000 },
    system: [{ type: 'text', text: prompt }],
    messages: messagesWithTurns(turns),
    tools: { glob: TOOL, grep: TOOL, read: TOOL, shell: TOOL, write: TOOL },
  }
}

let directory = ''
beforeEach(() => {
  directory = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-turn-budget-'))
  vi.stubEnv('XDG_CONFIG_HOME', path.join(directory, 'xdg'))
  vi.stubEnv('OPENCODE_CONFIG_DIR', path.join(directory, 'config'))
  vi.stubEnv('CRAFT_OPENCODE_MAX_TURNS', '')
  SESSION_TITLES.clear()
})
afterEach(() => {
  SESSION_TITLES.clear()
  vi.unstubAllEnvs()
  fs.rmSync(directory, { recursive: true, force: true })
})

/** Read the last system part text of a request. @param {Request} req */
const lastSystemText = req => req.system?.at(-1)?.text ?? ''

/** Sorted offered tool names on a request. @param {Request} req */
const toolNames = req => Object.keys(req.tools ?? {}).sort()

test('under soft cap (default 16 -> turns 0..13), review-task keeps its four tools and no budget notice is injected', () => {
  for (const turns of [0, 1, 13]) {
    const req = makeRequest(TASK_AGENT, turns)
    lighten(req, directory)
    assert.equal(req.system?.length, 1, `turns=${turns}`)
    assert.deepEqual(toolNames(req), ['glob', 'grep', 'read', 'shell'], `turns=${turns}`)
  }
})

test('at soft cap (turns 14 and 15 of 16), a wrap-up notice names remaining turns and tools stay intact', () => {
  const at14 = makeRequest(TASK_AGENT, 14)
  lighten(at14, directory)
  assert.equal(at14.system?.length, 2)
  assert.match(lastSystemText(at14), /2 turns remain \(14\/16 used\).*```craft-answer JSON/)
  assert.deepEqual(toolNames(at14), ['glob', 'grep', 'read', 'shell'])

  const at15 = makeRequest(TASK_AGENT, 15)
  lighten(at15, directory)
  assert.equal(at15.system?.length, 2)
  assert.match(lastSystemText(at15), /1 turn remains \(15\/16 used\).*```craft-answer JSON/)
  assert.deepEqual(toolNames(at15), ['glob', 'grep', 'read', 'shell'])
})

test('at hard cap (turns >= 16), all tools are stripped and a final-answer instruction is injected', () => {
  for (const turns of [16, 25]) {
    const req = makeRequest(TASK_AGENT, turns)
    lighten(req, directory)
    assert.equal(req.system?.length, 2, `turns=${turns}`)
    assert.match(lastSystemText(req), /Turn budget reached.*Tools are disabled.*```craft-answer JSON/, `turns=${turns}`)
    assert.deepEqual(toolNames(req), [], `turns=${turns}: all tools stripped`)
  }
})

test('non-review-task sessions (memory-recall, Rust lenses, user agents) are untouched by turn budgets even at 25 turns', () => {
  const recall = makeRequest(RECALL_AGENT, 25)
  recall.tools = { glob: TOOL, grep: TOOL, read: TOOL, iskron_search: TOOL }
  lighten(recall, directory)
  assert.equal(recall.system?.length, 1)
  assert.ok(toolNames(recall).includes('iskron_search'))

  const lens = makeRequest('rust-reviewer', 25)
  lighten(lens, directory)
  assert.equal(lens.system?.length, 1)
  assert.deepEqual(toolNames(lens), ['glob', 'grep', 'read', 'shell'])

  const user = makeRequest('build', 25)
  const before = structuredClone(user)
  lighten(user, directory)
  assert.deepEqual(user, before)
})

test('hookLightAgent applies turn budgets only on the context hook, never on compaction or generate', async () => {
  /** @type {Record<string, (input: Request) => void>} */
  const callbacks = {}
  const ctx = /** @type {import('./opencode-v2.js').V2Context} */ (
    /** @type {unknown} */ ({
      location: { directory },
      session: {
        hook: (/** @type {string} */ name, /** @type {(input: Request) => void} */ cb) => {
          callbacks[name] = cb
          return Promise.resolve({ dispose: () => Promise.resolve() })
        },
      },
    })
  )
  const dispose = await hookLightAgent(ctx, () => {})
  try {
    const ctxReq = makeRequest(TASK_AGENT, 16)
    callbacks['context']?.(ctxReq)
    assert.deepEqual(toolNames(ctxReq), [])
    assert.equal(ctxReq.system?.length, 2)

    for (const off of ['compaction', 'generate']) {
      const req = makeRequest(TASK_AGENT, 25)
      callbacks[off]?.(req)
      assert.deepEqual(toolNames(req), ['glob', 'grep', 'read', 'shell'], off)
      assert.equal(req.system?.length, 1, off)
    }
  } finally {
    await dispose()
  }
})

/** Verify one task title enforces `cap` (under at `cap - 3`, soft at `cap - 2`, hard at `cap`). @param {string} title @param {number} cap */
function assertTitleCap(title, cap) {
  SESSION_TITLES.set('ses_cap', title)
  const under = makeRequest(TASK_AGENT, cap - 3, 'ses_cap')
  lighten(under, directory)
  assert.equal(under.system?.length, 1, `${title} under`)
  assert.deepEqual(toolNames(under), ['glob', 'grep', 'read', 'shell'], `${title} under`)

  const soft = makeRequest(TASK_AGENT, cap - 2, 'ses_cap')
  lighten(soft, directory)
  assert.match(lastSystemText(soft), new RegExp(`2 turns remain \\(${cap - 2}/${cap} used\\)`), `${title} soft`)

  const hard = makeRequest(TASK_AGENT, cap, 'ses_cap')
  lighten(hard, directory)
  assert.deepEqual(toolNames(hard), [], `${title} hard`)
}

test('task-specific caps tighten verify/scout/dedup to 8 and widen reconciler/negative-space to 20 via SESSION_TITLES', () => {
  for (const title of [
    'craft review: verify:src/a.rs:10#c1',
    'craft review: verify-batch:src/a.rs(3)',
    'craft review: scout:rust',
    'craft review: dedup:rust',
    'craft audit: verify 3 rust finding(s)',
  ]) {
    assertTitleCap(title, 8)
  }
  for (const title of [
    'craft review: lens:rust:reconciler r1',
    'craft review: lens:rust:reconciler r1 verify',
    'craft review: lens:general:negative-space r1',
    'craft review: lens:rust+general:negative-space r1',
  ]) {
    assertTitleCap(title, 20)
  }
  for (const title of [
    'craft review: lens:rust:contract r1 unit:verify',
    'craft review: lens:rust:correctness r1 dedup',
    'craft review: lens:rust:errors r1 reconciler',
    'craft review: lens:rust:contract r1 unit:negative-space',
  ]) {
    assertTitleCap(title, 16)
  }
})

test('CRAFT_OPENCODE_MAX_TURNS overrides task and default caps; invalid values are ignored', () => {
  const req = /** @type {Record<string, unknown>} */ (/** @type {unknown} */ (makeRequest(TASK_AGENT, 5)))
  applyTurnBudget(req, 'craft review: lens:rust:reconciler', { CRAFT_OPENCODE_MAX_TURNS: '5' })
  assert.deepEqual(Object.keys(/** @type {Record<string, unknown>} */ (req['tools'])), [])

  // Small cap = 1: turn 0 is untouched, turn 1 hits hard cap immediately.
  const cap1Turn0 = /** @type {Record<string, unknown>} */ (/** @type {unknown} */ (makeRequest(TASK_AGENT, 0)))
  applyTurnBudget(cap1Turn0, undefined, { CRAFT_OPENCODE_MAX_TURNS: '1' })
  assert.equal(/** @type {unknown[]} */ (cap1Turn0['system']).length, 1)

  const cap1Turn1 = /** @type {Record<string, unknown>} */ (/** @type {unknown} */ (makeRequest(TASK_AGENT, 1)))
  applyTurnBudget(cap1Turn1, undefined, { CRAFT_OPENCODE_MAX_TURNS: '1' })
  assert.deepEqual(Object.keys(/** @type {Record<string, unknown>} */ (cap1Turn1['tools'])), [])

  // Invalid env values fall back to default 16.
  for (const bad of ['0', '-4', 'abc', '999']) {
    const fallback = /** @type {Record<string, unknown>} */ (/** @type {unknown} */ (makeRequest(TASK_AGENT, 10)))
    applyTurnBudget(fallback, undefined, { CRAFT_OPENCODE_MAX_TURNS: bad })
    assert.equal(/** @type {unknown[]} */ (fallback['system']).length, 1, bad)
  }
})
