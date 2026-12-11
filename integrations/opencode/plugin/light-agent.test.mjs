// The light agents' context on OpenCode 2.x (light-agent.ts) — the review-task agent's and the four Rust lens agents'
// (realm @nick/craft, nodes #694, #695, #714) — over model requests shaped as opencode 2.2.7 handed them to a probe
// plugin's `context`, `compaction` and `generate` hooks (node #697): four system parts, the messages, and `tools` as a
// record — changed in place, the one change the host keeps.
import { afterEach, beforeEach, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseMarkdown } from './frontmatter.ts'
import { hookLightAgent, lighten as lightenRequest } from './light-agent.ts'
import { hasConsumerAgentFile, lensRules } from './lens-permissions.ts'
import { TASK_AGENT } from './review-children.ts'

/** @typedef {import('./opencode-v2.js').V2ContextHookInput} Request */
/** @typedef {import('./opencode-v2.js').V2SystemPart} SystemPart */
/** @typedef {import('./opencode-v2.js').V2ModelMessage} Message */

const FILES = agentFiles()
let directory = ''
/** @param {Request} input */
const lighten = input => lightenRequest(input, directory)
beforeEach(() => {
  directory = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-light-'))
  vi.stubEnv('XDG_CONFIG_HOME', path.join(directory, 'xdg'))
  vi.stubEnv('OPENCODE_CONFIG_DIR', path.join(directory, 'config'))
})
afterEach(() => {
  vi.unstubAllEnvs()
  fs.rmSync(directory, { recursive: true, force: true })
})
const MODEL_NOTE = '# Your Model\n- Name: fake-model\n- Provider ID: fake\n- Model ID: fake-model'
const WORKTREE_NOTE = 'When you create a worktree outside the current working directory, make it the working one.'
const RULES = 'Instructions from: /probe/proj/AGENTS.md\n# Probe project rules\n\nPROBE-PROJECT-RULES-MARKER-7f3a\n\nAlways answer with the word PINEAPPLE.\n'
const DATE = "Today's date: Thu Nov 26 2026"
const ENV_HEAD = 'Here is some useful information about the environment you are running in:'
const ENV = `${ENV_HEAD}\n<env>\n  Working directory: /probe/proj\n  Platform: linux\n</env>`
const OWN = `${DATE}\n\n${ENV}`
const KEYS = ['core/instructions', 'core/date', 'core/environment']
const TOOL = { description: 'a tool', input: { type: 'object' } }
const RULES_OF_THE_REPOSITORY = /PROBE-PROJECT-RULES-MARKER|PROBE-SUB-RULES-MARKER|Instructions from:|PINEAPPLE/
/** The four Rust lens agents, closed as the review-task agent is (realm @nick/craft, node #714), by agent name. */
const LENSES = ['rust-architecture-reviewer', 'rust-miri', 'rust-reviewer', 'rust-security-scanner']
const FOUR = ['glob', 'grep', 'read', 'shell']
/** What the hooks say of a request they could not lighten: once per reason, for the review-task agent and the lenses alike. */
const SAID = "craft: could not lighten the review-task and Rust lens agents' context on this OpenCode: "
/** A rule file the host loaded on the way, from a subdirectory with rules of its own. */
const RULES_OF_SUB = 'Instructions from: /probe/proj/sub/AGENTS.md\n# Sub project rules\n\nPROBE-SUB-RULES-MARKER-9c1d'

/**
 * The system part that carries the repository's instructions: the section texts joined by blank lines, each named
 * under `metadata`.
 * @param {string[]} keys
 * @param {string[]} texts
 * @returns {SystemPart}
 */
function contexts(keys, texts) {
  const instructions = keys.map((key, i) => ({ key, text: /** @type {string} */ (texts[i]) }))
  return { type: 'text', text: texts.join('\n\n'), metadata: { experimental: { instructions } } }
}

/** A message as the hook saw the task and the notices: one text part. @param {string} role @param {string} text @param {{ id?: string }} [extra] */
function textMessage(role, text, extra = {}) {
  return { role, content: [{ type: 'text', text }], ...extra }
}

/** A model request as the probe recorded it. @param {string} [agent] @returns {Request} */
function request(agent = TASK_AGENT) {
  const prompt = FILES[agent]?.body ?? 'A consumer agent.'
  return {
    sessionID: 'ses_1',
    agent,
    model: { id: 'fake-model', providerID: 'fake' },
    options: { maxTokens: 32000 },
    system: [{ type: 'text', text: prompt }, { type: 'text', text: MODEL_NOTE }, contexts(KEYS, [RULES, DATE, ENV]), { type: 'text', text: WORKTREE_NOTE }],
    messages: [textMessage('user', 'Review the change in lib/ and answer as one JSON object.', { id: 'msg_1' })],
    tools: { glob: TOOL, grep: TOOL, read: TOOL, shell: TOOL, write: TOOL, skill: TOOL, webfetch: TOOL },
  }
}

/** The request's instructions part, the third of four. @param {Request} input @returns {SystemPart} */
function instructionsPart(input) {
  return /** @type {SystemPart} */ (input.system?.[2])
}

/** Every text the request still offers the model, system parts and messages alike. @param {Request} input */
function textsOf(input) {
  const ofMessage = (/** @type {Message} */ m) => (typeof m.content === 'string' ? m.content : m.content.map(c => c.text ?? '').join('\n'))
  return [...(input.system ?? []).map(p => p.text), ...(input.messages ?? []).map(ofMessage)]
}

/** A request after the lightening: the instructions part is the host's own, four tools are offered by the same record, and no text of the repository's rules is left. @param {Request} input */
function assertCut(input) {
  assert.equal(instructionsPart(input).text, OWN)
  assert.equal(input.system?.length, 4)
  assert.deepEqual(Object.keys(input.tools ?? {}).sort(), FOUR)
  for (const text of textsOf(input)) assert.doesNotMatch(text, RULES_OF_THE_REPOSITORY)
}

/** Whether the lightening changed the request at all. @param {Request} input */
function changedByLighten(input) {
  const before = JSON.stringify(input)
  lighten(input)
  return JSON.stringify(input) !== before
}

/**
 * A request outside the steps, as the probe recorded it (node #697): `compaction` — the conversation as the host stored
 * it, craft tools offered, an instruction-change notice; `generate` — no token limit, the request's own prompt
 * last, a user message without an id. Both carry a rule file the host loaded from a subdirectory.
 * @param {string} agent @param {'compaction' | 'generate'} kind @returns {Request}
 */
function offStep(agent, kind) {
  const input = request(agent)
  input.options = kind === 'compaction' ? { maxTokens: 30000 } : {}
  input.tools = { ...input.tools, audit: TOOL, review: TOOL, 'triage-findings': TOOL }
  const answer = textMessage('assistant', 'DONE-SUB', { id: 'msg_3' })
  const last =
    kind === 'compaction'
      ? textMessage('system', `The instructions changed:\n${RULES}`)
      : { role: 'user', content: [{ type: 'text', text: 'This is a keep-alive request. Reply with exactly: OK' }] }
  input.messages = [
    textMessage('user', 'Read the note in sub/ and report it.', { id: 'msg_1' }),
    textMessage('user', RULES_OF_SUB, { id: 'msg_2' }),
    answer,
    last,
  ]
  return input
}

/** The shipped agent files by id, read as the plugin reads them. @returns {Record<string, import('./frontmatter.ts').Markdown>} */
function agentFiles() {
  const dir = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'agents')
  const ids = fs.readdirSync(dir).filter(f => f.endsWith('.md'))
  return Object.fromEntries(ids.map(f => [f.slice(0, -3), parseMarkdown(fs.readFileSync(path.join(dir, f), 'utf8'))]))
}

/** A 2.x context's `session.hook` alone: the callbacks it was given, by name. `refuse` names the one it refuses, or `true` for every.
 * @param {boolean | string} [refuse] */
function fakeHooks(refuse = false) {
  /** @type {Record<string, (input: any) => unknown>} */
  const callbacks = {}
  let disposed = 0
  const registration = {
    dispose: () => {
      disposed++
      return Promise.resolve()
    },
  }
  const ctx = /** @type {import('./opencode-v2.js').V2Context} */ (
    /** @type {unknown} */ ({
      location: { directory },
      session: {
        hook: (/** @type {string} */ name, /** @type {any} */ callback) => {
          if (refuse === true || refuse === name) return Promise.reject(new Error('session.hook is not a function'))
          callbacks[name] = callback
          return Promise.resolve(registration)
        },
      },
    })
  )
  return { ctx, callbacks, disposed: () => disposed }
}

test("review-task's request keeps the host's date and environment, and nothing of the repository's rules", () => {
  const input = request()
  const part = instructionsPart(input)
  const rest = /** @type {SystemPart[]} */ ([input.system?.[0], input.system?.[1], input.system?.[3]])
  const restTexts = rest.map(p => p.text)
  lighten(input)
  assert.equal(part.text, OWN)
  assert.deepEqual(
    part.metadata?.experimental?.instructions?.map(i => i.key),
    ['core/date', 'core/environment'],
    'the list the host keeps beside the text says the same as the text',
  )
  assert.equal(input.system?.length, 4)
  assert.deepEqual(
    rest.map(p => p.text),
    restTexts,
    'the agent prompt, the model note and the worktree note stay',
  )
  const system = /** @type {SystemPart[]} */ (input.system)
  assert.ok(
    system.every(p => p === part || rest.includes(p)),
    'no part is replaced by another',
  )
  for (const text of textsOf(input)) assert.doesNotMatch(text, RULES_OF_THE_REPOSITORY)
})

test('a date and an environment quoted inside the rules are not kept, whichever way the part is read', () => {
  const quoted = OWN.replaceAll('/probe/proj', '/other/proj')
  const quoting = `${RULES}\n\nAnother project's context, for comparison:\n${quoted}`
  const text = [quoting, DATE, ENV].join('\n\n')
  const byList = request()
  byList.system?.splice(2, 1, contexts(KEYS, [quoting, DATE, ENV]))
  const byUntrustedList = request()
  byUntrustedList.system?.splice(2, 1, { ...contexts(KEYS, [RULES, DATE, ENV]), text })
  const byText = request()
  byText.system?.splice(2, 1, { type: 'text', text })
  for (const input of [byList, byUntrustedList, byText]) {
    lighten(input)
    assert.equal(instructionsPart(input).text, OWN)
    assert.equal(input.system?.length, 4)
  }
})

test("an environment block read by the text is the host's own wherever on its line the heading starts", () => {
  // A rule file that ends with an env-like block is cut to it the same way: refusing the block left the rules whole.
  const inline = request()
  inline.system?.splice(2, 1, { type: 'text', text: `${RULES}\nThe environment, for comparison: ${ENV}` })
  lighten(inline)
  assert.equal(instructionsPart(inline).text, ENV)
})

test('a part whose list no longer accounts for its text is read by its text, and the list is left alone', () => {
  const input = request()
  const part = instructionsPart(input)
  part.text = `${RULES}\nExtra from a newer host.\n\n${DATE}\n\n${ENV}`
  const list = part.metadata?.experimental?.instructions
  lighten(input)
  assert.equal(part.text, OWN)
  assert.equal(part.metadata?.experimental?.instructions, list, 'a list that was not trusted is not rewritten')
})

test('an environment block followed by one newline still ends the text: the allowance is one newline, not seen on 2.2.7', () => {
  // Every part recorded on 2.2.7 ended at `</env>`. One newline after it is allowed so that a formatting change does
  // not leave the rules in a request read by its text; a second is not the block's end, and a part that names sections goes.
  const text = `${RULES}\n\n${DATE}\n\n${ENV}\n`
  const byUntrustedList = request()
  byUntrustedList.system?.splice(2, 1, { ...contexts(KEYS, [RULES, DATE, ENV]), text })
  const byText = request()
  byText.system?.splice(2, 1, { type: 'text', text })
  const doubled = request()
  doubled.system?.splice(2, 1, { ...contexts(KEYS, [RULES, DATE, ENV]), text: `${text}\n` })
  for (const input of [byUntrustedList, byText]) {
    lighten(input)
    assert.equal(instructionsPart(input).text, `${OWN}\n`)
    assert.equal(input.system?.length, 4)
  }
  lighten(doubled)
  assert.equal(doubled.system?.length, 3)
})

test('an instructions part that cannot be cut is removed from the request, not sent with the rules', () => {
  const rulesLast = request()
  instructionsPart(rulesLast).text = `${ENV}\n\n${RULES}`
  const appended = request()
  instructionsPart(appended).text += '\n\nAppended by a newer host.'
  const nothingOwn = request()
  nothingOwn.system?.splice(2, 1, contexts(['core/instructions', 'core/skills'], [RULES, 'Skills available: none']))
  for (const input of [rulesLast, appended, nothingOwn]) {
    const kept = /** @type {SystemPart[]} */ (input.system?.filter(p => p.metadata === undefined))
    const before = kept.map(p => p.text)
    lighten(input)
    assert.deepEqual(input.system, kept, 'the other parts stay, in their order')
    assert.deepEqual(
      kept.map(p => p.text),
      before,
    )
  }
})

test('a rule file the host loads on the way is dropped from the messages, and the task stays', () => {
  const SUB_RULES = 'Instructions from: /probe/proj/sub/AGENTS.md\n# Sub project rules\n\nPROBE-SUB-RULES-MARKER-9c1d'
  const inParts = request()
  inParts.messages?.push(textMessage('user', SUB_RULES, { id: 'msg_9' }))
  const inString = request()
  inString.messages?.push({ id: 'msg_9', role: 'user', content: SUB_RULES })
  for (const input of [inParts, inString]) {
    const task = input.messages?.[0]
    lighten(input)
    assert.deepEqual(input.messages, [task])
  }
})

test("an instruction change's notice is dropped; a system message that is not only text and a compaction summary stay", () => {
  const input = request()
  const task = input.messages?.[0]
  assert.ok(task, 'the request carries the task')
  const call = { id: 'msg_3', role: 'assistant', content: [{ type: 'tool-call', toolName: 'read' }] }
  const result = { role: 'tool', content: [{ type: 'tool-result', toolName: 'read' }] }
  const effort = { role: 'system', content: [{ type: 'effort', effort: 'high' }] }
  const summary = textMessage('user', '<conversation-checkpoint>\nEarlier, the assistant read lib/a.ts.\n</conversation-checkpoint>', {
    id: 'msg_5',
  })
  input.messages = [
    textMessage('system', `The instructions changed:\n${RULES}`),
    task,
    call,
    result,
    textMessage('system', 'Previously loaded instructions no longer apply.'),
    effort,
    summary,
  ]
  lighten(input)
  assert.deepEqual(input.messages, [task, call, result, effort, summary])
})

test('with no date line before the environment, the last line of the rules is not taken for the date', () => {
  const text = `${RULES}\n\n${ENV}`
  const untrustedList = request()
  untrustedList.system?.splice(2, 1, { ...contexts(KEYS, [RULES, DATE, ENV]), text })
  const byText = request()
  byText.system?.splice(2, 1, { type: 'text', text })
  for (const input of [untrustedList, byText]) {
    lighten(input)
    assert.equal(instructionsPart(input).text, ENV)
  }
})

test('only a user message that begins as a rule file goes: one that quotes the marker, and a reply that begins with it, stay', () => {
  const quoting = textMessage('user', 'The file says "Instructions from: /probe/proj/sub/AGENTS.md" at its top.', { id: 'msg_7' })
  const reply = textMessage('assistant', 'Instructions from: /probe/proj/sub/AGENTS.md was loaded; the note says KIWI.', {
    id: 'msg_8',
  })
  const input = request()
  const task = input.messages?.[0]
  assert.ok(task, 'the request carries the task')
  input.messages = [task, quoting, reply]
  lighten(input)
  assert.deepEqual(input.messages, [task, quoting, reply])
})

test("each Rust lens agent's request is lightened as the review-task agent's: the host's date and environment, four tools, nothing of the repository's rules", () => {
  for (const agent of LENSES) {
    const input = request(agent)
    lighten(input)
    assertCut(input)
  }
})

test("another agent's request passes as it came", () => {
  const input = request('general')
  const before = structuredClone(input)
  const { system, messages, tools } = input
  lighten(input)
  assert.deepEqual(input, before)
  assert.ok(input.system === system && input.messages === messages && input.tools === tools)
})

test("a request of any other agent passes as it came: a name that only begins or ends like a light agent's, an object for an agent, no agent", () => {
  const near = ['general', 'build', 'rust-reviewer-2', 'rust-reviewerX', 'xrust-reviewer', 'review-task-2', 'Rust-Reviewer', 'rust-miri ', '']
  for (const agent of near) assert.equal(changedByLighten(request(agent)), false, agent)
  const object = request()
  Object.assign(object, { agent: { name: TASK_AGENT } })
  assert.equal(changedByLighten(object), false)
  const none = request()
  Object.assign(none, { agent: undefined })
  assert.equal(changedByLighten(none), false)
})

test("the memory recall's agent is never lightened: its rules and the store's tools reach it as they came", () => {
  const input = request('memory-recall')
  input.tools = { ...input.tools, iskron_search: TOOL }
  const before = structuredClone(input)
  lighten(input)
  assert.deepEqual(input, before)
})

test('four tools are offered by the same record; a list of tools is not read as one', () => {
  const input = request()
  const { tools } = input
  // The host's hand is not the interface's promise: a list where a record is due.
  const listed = request()
  Object.assign(listed, { tools: [{ name: 'glob' }, { name: 'write' }] })
  lighten(input)
  lighten(listed)
  assert.equal(input.tools, tools)
  assert.deepEqual(Object.keys(input.tools ?? {}).sort(), ['glob', 'grep', 'read', 'shell'])
  assert.equal(listed.tools?.['length'], 2)
})

test("the hooks sit on `context`, `compaction` and `generate`; `context` lightens review-task's requests, passes every other agent's, and all are disposed with the plugin", async () => {
  const f = fakeHooks()
  const dispose = await hookLightAgent(f.ctx, () => {})
  assert.deepEqual(Object.keys(f.callbacks), ['context', 'compaction', 'generate'])
  const light = request()
  const other = request('general')
  const otherBefore = JSON.stringify(other)
  f.callbacks['context']?.(light)
  f.callbacks['context']?.(other)
  assert.equal(instructionsPart(light).text, OWN)
  assert.deepEqual(Object.keys(light.tools ?? {}).sort(), ['glob', 'grep', 'read', 'shell'])
  assert.equal(JSON.stringify(other), otherBefore)
  await dispose()
  assert.equal(f.disposed(), 3)
})

test('a compaction request is lightened the same way: the rule file the host stored and the notices go, the rest of the conversation stays', async () => {
  const f = fakeHooks()
  const dispose = await hookLightAgent(f.ctx, () => {})
  const SUB_RULES = 'Instructions from: /probe/proj/sub/AGENTS.md\n# Sub project rules\n\nPROBE-SUB-RULES-MARKER-9c1d'
  // Shaped as the probe recorded the `compaction` hook's input: the conversation as the host stored it, before it appends
  // the summarizer's instruction (node #697).
  const compaction = request()
  compaction.options = { maxTokens: 30000 }
  compaction.tools = { ...compaction.tools, review: TOOL, audit: TOOL, 'triage-findings': TOOL }
  const task = textMessage('user', 'Read the note in sub/ and report it.', { id: 'msg_1' })
  const call = {
    id: 'msg_2',
    role: 'assistant',
    content: [{ type: 'tool-call', id: 'call_fake_1', name: 'read', input: { path: '/probe/proj/sub/note.txt' }, providerExecuted: false }],
  }
  const result = {
    role: 'tool',
    content: [{ type: 'tool-result', id: 'call_fake_1', name: 'read', result: { type: 'text', value: 'A plain note.' }, providerExecuted: false }],
  }
  const answer = textMessage('assistant', 'DONE-SUB', { id: 'msg_3' })
  compaction.messages = [
    task,
    call,
    result,
    textMessage('user', SUB_RULES, { id: 'msg_4' }),
    textMessage('system', `The instructions changed:\n${RULES}`),
    answer,
  ]
  f.callbacks['compaction']?.(compaction)
  assert.equal(instructionsPart(compaction).text, OWN)
  assert.deepEqual(Object.keys(compaction.tools ?? {}).sort(), ['glob', 'grep', 'read', 'shell'])
  assert.deepEqual(compaction.messages, [task, call, result, answer])
  for (const text of textsOf(compaction)) assert.doesNotMatch(text, RULES_OF_THE_REPOSITORY)
  const other = request('general')
  const otherBefore = JSON.stringify(other)
  f.callbacks['compaction']?.(other)
  assert.equal(JSON.stringify(other), otherBefore, "another agent's compaction passes as it came")
  await dispose()
})

test('a `generate` request is lightened the same way: the rule file the host stored and the notices go, the request stays', async () => {
  const f = fakeHooks()
  const dispose = await hookLightAgent(f.ctx, () => {})
  const SUB_RULES = 'Instructions from: /probe/proj/sub/AGENTS.md\n# Sub project rules\n\nPROBE-SUB-RULES-MARKER-9c1d'
  // Shaped as the probe recorded the `generate` hook's input (the host's cache warming, and the session's `generate`
  // route): the conversation as the host stored it, no token limit in `options`, craft's tools offered, and
  // the request's own prompt last, a user message without an id (node #697).
  const generate = request()
  generate.options = {}
  generate.tools = { glob: TOOL, grep: TOOL, read: TOOL, review: TOOL, audit: TOOL, shell: TOOL, skill: TOOL, 'triage-findings': TOOL }
  const task = textMessage('user', 'Read the note in sub/ and report it.', { id: 'msg_1' })
  const answer = textMessage('assistant', 'DONE-SUB', { id: 'msg_3' })
  const ask = { role: 'user', content: [{ type: 'text', text: 'This is a keep-alive request. Reply with exactly: OK' }] }
  generate.messages = [task, textMessage('user', SUB_RULES, { id: 'msg_2' }), answer, ask]
  f.callbacks['generate']?.(generate)
  assert.equal(instructionsPart(generate).text, OWN)
  assert.deepEqual(Object.keys(generate.tools ?? {}).sort(), ['glob', 'grep', 'read', 'shell'])
  assert.deepEqual(generate.messages, [task, answer, ask])
  assert.equal(generate.options['maxTokens'], undefined, 'the request is left without a token limit, as it came')
  for (const text of textsOf(generate)) assert.doesNotMatch(text, RULES_OF_THE_REPOSITORY)
  const other = request('general')
  const otherBefore = JSON.stringify(other)
  f.callbacks['generate']?.(other)
  assert.equal(JSON.stringify(other), otherBefore, "another agent's generate request passes as it came")
  await dispose()
})

test('a compaction or `generate` request of each Rust lens agent is lightened the same way', async () => {
  const f = fakeHooks()
  const dispose = await hookLightAgent(f.ctx, () => {})
  for (const agent of LENSES) {
    const compaction = offStep(agent, 'compaction')
    f.callbacks['compaction']?.(compaction)
    assertCut(compaction)
    assert.deepEqual(
      compaction.messages?.map(m => m.id),
      ['msg_1', 'msg_3'],
      `${agent}: the notice goes, the conversation stays`,
    )
    const generate = offStep(agent, 'generate')
    f.callbacks['generate']?.(generate)
    assertCut(generate)
    assert.deepEqual(
      generate.messages?.map(m => m.id),
      ['msg_1', 'msg_3', undefined],
      `${agent}: the request's own prompt stays`,
    )
  }
  await dispose()
})

for (const hook of /** @type {const} */ (['context', 'compaction', 'generate'])) {
  test(`${hook} preserves a config agent with frontmatter-only changes`, async () => {
    const folder = path.join(directory, '.opencode', 'agents')
    fs.mkdirSync(folder, { recursive: true })
    const f = fakeHooks()
    for (const id of [TASK_AGENT, ...LENSES]) {
      const shipped = fs.readFileSync(new URL(`../agents/${id}.md`, import.meta.url), 'utf8')
      fs.writeFileSync(path.join(folder, `${id}.md`), shipped.replace(/^description:.*$/m, 'description: My agent'))
    }
    const dispose = await hookLightAgent(f.ctx)
    const fire = f.callbacks[hook]
    assert.ok(fire)
    for (const id of [TASK_AGENT, ...LENSES]) {
      const input = hook === 'context' ? request(id) : offStep(id, hook)
      const before = structuredClone(input)
      fire(input)
      assert.deepEqual(input, before, id)
    }
    await dispose()
  })

  test(`${hook} leaves a same-name consumer agent's whole request untouched`, async () => {
    const f = fakeHooks()
    const dispose = await hookLightAgent(f.ctx)
    const fire = f.callbacks[hook]
    assert.ok(fire)
    for (const id of [TASK_AGENT, ...LENSES]) {
      const input = hook === 'context' ? request(id) : offStep(id, hook)
      const prompt = input.system?.[0]
      assert.ok(prompt)
      const shipped = prompt.text
      // Even quoting the shipped prompt in a later part doesn't make it the effective agent prompt.
      input.system?.push({ type: 'text', text: shipped })
      const other = FILES[id === TASK_AGENT ? 'rust-reviewer' : TASK_AGENT]
      assert.ok(other)
      for (const body of [`${shipped}\n\nFollow the consumer's review policy.`, other.body]) {
        prompt.text = body
        const before = structuredClone(input)
        fire(input)
        assert.deepEqual(input, before, id)
      }
    }
    await dispose()
  })
}

// A child's deadline catches a hang (a FIFO read), not a slow run: a loaded host takes seconds per run.
const CHILD_DEADLINE_MS = 30_000

/** Install the real delivery into the isolated project or XDG tree; never update dependencies in the checkout under test. @param {string} scope */
function install(scope, script = fileURLToPath(new URL('../install.sh', import.meta.url))) {
  const npm = path.join(directory, 'npm')
  fs.writeFileSync(npm, '#!/bin/sh\nexit 0\n', { mode: 0o755 })
  execFileSync('bash', [script, scope], {
    cwd: directory,
    env: { ...process.env, PATH: `${directory}:${process.env['PATH']}` },
    timeout: CHILD_DEADLINE_MS,
  })
}

/** @param {ReturnType<typeof fakeHooks>} f @param {string} id @param {boolean} stock */
function checkInstalledHooks(f, id, stock) {
  for (const hook of /** @type {const} */ (['context', 'compaction', 'generate'])) {
    const input = hook === 'context' ? request(id) : offStep(id, hook)
    const before = structuredClone(input)
    const fire = f.callbacks[hook]
    assert.ok(fire)
    fire(input)
    if (stock) assertCut(input)
    else assert.deepEqual(input, before, `${id} ${hook}: respect the frontmatter override`)
  }
}

test.each(['--project', '--global'])('%s installer renders are light until edited in place, on every hook', async scope => {
  install(scope)
  const folder = path.join(directory, scope === '--project' ? '.opencode' : 'xdg/opencode', 'agents')
  const f = fakeHooks()
  const dispose = await hookLightAgent(f.ctx)
  for (const id of LENSES) {
    const file = path.join(folder, `${id}.md`)
    const stock = fs.readFileSync(file, 'utf8')
    // Preserve the byte count (YAML permits trailing spaces) to exercise the contents check too.
    const personal = stock.replace(/: allow$/m, ': ask  ')
    assert.notEqual(personal, stock)
    for (const text of [stock, personal, stock]) {
      fs.writeFileSync(file, text)
      checkInstalledHooks(f, id, text === stock)
    }
    assert.equal(lensRules(directory, directory).has(id), false, 'config supplies its own permissions')
  }
  await dispose()
})

test.each(['--project', '--global'].flatMap(scope => LENSES.map(id => ({ scope, id }))))(
  '$scope $id recognizes only exact legacy and mode-qualified registrations on all hooks',
  async ({ scope, id }) => {
    install(scope)
    const folder = path.join(directory, scope === '--project' ? '.opencode' : 'xdg/opencode', 'agents')
    const f = fakeHooks()
    const dispose = await hookLightAgent(f.ctx, () => {})
    const file = path.join(folder, `${id}.md`)
    const stock = fs.readFileSync(file, 'utf8')
    const stem = `../.craft-rendered-${id}-${createHash('sha256').update(stock).digest('hex')}`
    for (const suffix of ['', '-m644', '-m600', '-m400', '-m000', '-m0644', '-m777', '-m600-extra', '-m600.md\n']) {
      const target = `${stem}${suffix}.md`
      fs.unlinkSync(file)
      fs.writeFileSync(path.resolve(folder, target), stock)
      fs.symlinkSync(target, file)
      checkInstalledHooks(f, id, ['', '-m644', '-m600', '-m400', '-m000'].includes(suffix))
    }
    const target = `${stem}-m600.md`
    fs.unlinkSync(file)
    fs.symlinkSync(target, file)
    for (const text of [
      stock.replace(/: allow$/m, ': ask  '),
      stock.replace(/^description:.*$/m, 'description: Consumer marker'),
      `${stock}Consumer marker\n`,
    ]) {
      fs.writeFileSync(file, text)
      checkInstalledHooks(f, id, false)
    }
    fs.writeFileSync(file, stock)
    checkInstalledHooks(f, id, true)
    const wrongHash = target.replace(/[0-9a-f]{64}/, '0'.repeat(64))
    fs.writeFileSync(path.resolve(folder, wrongHash), stock)
    for (const other of [path.resolve(folder, target), `../agents/${target}`, wrongHash, `${stem}-m600.md\n`]) {
      fs.unlinkSync(file)
      if (other.endsWith('\n')) fs.writeFileSync(path.resolve(folder, other), stock)
      fs.symlinkSync(other, file)
      checkInstalledHooks(f, id, false)
    }
    await dispose()
  },
)

test.each(["café's craft", 'craft[1]'])('recognizes actual installer output from checkout %s', name => {
  const root = path.join(directory, name)
  const oc = path.join(root, 'integrations/opencode')
  fs.mkdirSync(oc, { recursive: true })
  fs.cpSync(new URL('../agents', import.meta.url), path.join(oc, 'agents'), { recursive: true })
  const script = path.join(oc, 'install.sh')
  fs.copyFileSync(new URL('../install.sh', import.meta.url), script)
  install('--project', script)
  for (const id of LENSES) assert.equal(hasConsumerAgentFile(directory, id, root), false, id)
})

test('review-task still uses its installation link; old checkout lens destinations are not current renders', () => {
  const folder = path.join(directory, 'config', 'agent')
  fs.mkdirSync(folder, { recursive: true })
  for (const id of [TASK_AGENT, ...LENSES]) {
    const target = path.join(directory, 'integrations', 'opencode', id === TASK_AGENT ? 'agents' : '.installed-agents', `${id}.md`)
    fs.mkdirSync(path.dirname(target), { recursive: true })
    fs.writeFileSync(target, 'fixture')
    const link = path.join(folder, `${id}.md`)
    fs.symlinkSync(target, link)
    assert.equal(hasConsumerAgentFile(directory, id, directory), id !== TASK_AGENT, id)
    assert.equal(lensRules(directory, directory).has(id), false, 'the link grants no package permission')
    fs.unlinkSync(link)
    const personal = path.join(directory, `${id}.md`)
    fs.copyFileSync(target, personal)
    fs.symlinkSync(personal, link)
    assert.equal(hasConsumerAgentFile(directory, id, directory), true, id)
  }
})

test('the hooks require the exact registration and an ordinary, complete render on each read', async () => {
  install('--project')
  const id = 'rust-reviewer'
  const config = path.join(directory, '.opencode')
  const folder = path.join(config, 'agents')
  const file = path.join(folder, `${id}.md`)
  const target = fs.readlinkSync(file)
  const out = fs.realpathSync(file)
  const stock = fs.readFileSync(out)
  const f = fakeHooks()
  const dispose = await hookLightAgent(f.ctx, () => {})
  const fire = f.callbacks['context']
  assert.ok(fire)
  /** @param {string} reason */
  const untouched = reason => {
    const input = request(id)
    const before = structuredClone(input)
    fire(input)
    assert.deepEqual(input, before, reason)
  }
  const edited = stock.toString().replace(/: allow$/m, ': ask')
  const hashed = target.replace(/[0-9a-f]{64}/, createHash('sha256').update(edited).digest('hex'))
  fs.writeFileSync(path.resolve(folder, hashed), edited)
  const wrong = target.replace(/[0-9a-f]{64}/, '0'.repeat(64))
  fs.writeFileSync(path.resolve(folder, wrong), stock)
  for (const other of [out, `../agents/${target}`, wrong, hashed]) {
    fs.unlinkSync(file)
    fs.symlinkSync(other, file)
    untouched(other)
  }
  fs.unlinkSync(file)
  fs.symlinkSync(target, file)
  for (const dir of [folder, config]) {
    fs.renameSync(dir, `${dir}.moved`)
    fs.symlinkSync(`${dir}.moved`, dir)
    untouched('redirected directory')
    fs.unlinkSync(dir)
    fs.renameSync(`${dir}.moved`, dir)
  }
  const singular = path.join(config, 'agent')
  fs.renameSync(folder, singular)
  untouched('singular folder')
  fs.renameSync(singular, folder)
  const extra = path.join(directory, 'config')
  fs.renameSync(config, extra)
  untouched('not an installer destination')
  fs.renameSync(extra, config)
  fs.appendFileSync(out, 'x')
  untouched('trailing byte')
  fs.unlinkSync(out)
  untouched('missing target')
  fs.writeFileSync(`${out}.copy`, stock)
  fs.symlinkSync(`${out}.copy`, out)
  untouched('target is a symlink, even to the expected bytes')
  fs.unlinkSync(out)
  execFileSync('mkfifo', [out])
  const module = new URL('./lens-permissions.ts', import.meta.url).href
  const probe = `const {hasConsumerAgentFile} = await import(process.argv[1]); if (!hasConsumerAgentFile(process.cwd(), process.argv[2])) process.exit(1)`
  execFileSync(process.execPath, ['--experimental-strip-types', '--input-type=module', '-e', probe, module, id], { cwd: directory, timeout: CHILD_DEADLINE_MS })
  fs.unlinkSync(out)
  fs.writeFileSync(out, stock)
  const input = request(id)
  fire(input)
  assertCut(input)
  await dispose()
})

test('rejects wrong type and size before reading, and bounds the read if the file grows after stat', async () => {
  install('--project')
  const id = 'rust-reviewer'
  const file = path.join(directory, '.opencode/agents', `${id}.md`)
  const size = fs.statSync(file).size
  const read = vi.fn(fs.readSync)
  let ordinary = false
  let grow = false
  const stat = (/** @type {number} */ fd) => {
    const result = fs.fstatSync(fd)
    if (grow) fs.appendFileSync(file, 'x'.repeat(size))
    return { isFile: () => ordinary, size: result.size }
  }
  vi.resetModules()
  vi.doMock('node:fs', () => ({ ...fs, default: fs, fstatSync: stat, readSync: read }))
  try {
    const { hasConsumerAgentFile: personal } = await import('./lens-permissions.ts')
    assert.equal(personal(directory, id), true)
    assert.equal(read.mock.calls.length, 0, 'non-file')
    ordinary = true
    fs.appendFileSync(file, 'x')
    assert.equal(personal(directory, id), true)
    assert.equal(read.mock.calls.length, 0, 'wrong size')
    fs.truncateSync(file, size)
    grow = true
    assert.equal(personal(directory, id), true, 'changed size after stat')
    const buffer = read.mock.calls.at(-1)?.[1]
    assert.ok(Buffer.isBuffer(buffer) && buffer.length <= size + 1)
  } finally {
    vi.doUnmock('node:fs')
  }
})

test('a transient failure reading the shipped prompt leaves one request intact and retries the next', async () => {
  vi.resetModules()
  const read = vi.fn(fs.readFileSync).mockImplementationOnce(() => {
    throw new Error('temporary read failure')
  })
  vi.doMock('node:fs', () => ({ ...fs, default: fs, readFileSync: read }))
  try {
    const fresh = await import('./light-agent.ts')
    const f = fakeHooks()
    const log = vi.fn()
    const dispose = await fresh.hookLightAgent(f.ctx, log)
    const fire = f.callbacks['context']
    assert.ok(fire)
    const input = request()
    const before = structuredClone(input)
    fire(input)
    assert.deepEqual(input, before)
    assert.deepEqual(log.mock.calls, [[`${SAID}temporary read failure`]])
    fire(input)
    assertCut(input)
    await dispose()
  } finally {
    vi.doUnmock('node:fs')
  }
})

test('the agents the hooks lighten are the review-task agent and exactly the files that carry its closure', () => {
  const closure = JSON.stringify(FILES[TASK_AGENT]?.data['tools'])
  const closed = Object.keys(FILES)
    .filter(id => JSON.stringify(FILES[id]?.data['tools']) === closure)
    .sort()
  assert.deepEqual(closed, [...LENSES, TASK_AGENT].sort())
  for (const id of Object.keys(FILES)) assert.equal(changedByLighten(request(id)), closed.includes(id), id)
})

test('a 2.x that refuses one of the hooks keeps the other two, and says the refusal once', async () => {
  /** @type {string[]} */
  const logged = []
  const f = fakeHooks('compaction')
  const dispose = await hookLightAgent(f.ctx, line => logged.push(line))
  assert.deepEqual(Object.keys(f.callbacks), ['context', 'generate'])
  assert.deepEqual(logged, [`${SAID}compaction hook: session.hook is not a function`])
  for (const name of ['context', 'generate']) {
    const light = request()
    f.callbacks[name]?.(light)
    assert.equal(instructionsPart(light).text, OWN, name)
  }
  await dispose()
  assert.equal(f.disposed(), 2)
})

/**
 * Requests of `agent` the hook cannot read: not a record, no agent named, and parts, messages and tools of shapes
 * 2.2.7 never hands over. Only the last throws, and its reason names the agent, so that one agent's is told from
 * another's. @param {string} agent
 */
function unreadable(agent) {
  const sealed = {
    type: 'text',
    text: 'x',
    metadata: {
      get experimental() {
        throw new Error(`metadata is sealed: ${agent}`)
      },
    },
  }
  return [
    null,
    undefined,
    7,
    {},
    { agent },
    { agent, system: [null, 5, { type: 'text' }, { type: 'text', text: 'x', metadata: 7 }] },
    { agent, messages: [null, 3, {}, { role: 5, content: 'Instructions from: /x' }] },
    { agent, tools: ['glob'], system: 'not a list', messages: 'not a list' },
    { agent, system: [{ type: 'text', text: 5 }] },
    { agent, system: [request(agent).system?.[0], sealed, sealed] },
  ]
}

test('a request that cannot be read costs the host nothing, and each reason is logged once — for a Rust lens agent as for review-task', async () => {
  /** @type {string[]} */
  const logged = []
  const f = fakeHooks()
  const dispose = await hookLightAgent(f.ctx, line => logged.push(line))
  const fire = /** @type {(input: unknown) => void} */ (f.callbacks['context'])
  const agents = [TASK_AGENT, ...LENSES]
  for (const agent of agents) {
    for (const bad of unreadable(agent)) {
      assert.doesNotThrow(() => fire(bad))
      assert.doesNotThrow(() => fire(bad))
    }
  }
  assert.deepEqual(
    logged,
    agents.map(agent => `${SAID}metadata is sealed: ${agent}`),
    'one line per agent: each had its reason thrown twice, each reason is said once',
  )
  await dispose()
})

test('a refusal to register a hook is logged once per hook and leaves a disposer that resolves', async () => {
  /** @type {string[]} */
  const logged = []
  const f = fakeHooks(true)
  const dispose = await hookLightAgent(f.ctx, line => logged.push(line))
  const line = SAID
  assert.deepEqual(logged, [
    `${line}context hook: session.hook is not a function`,
    `${line}compaction hook: session.hook is not a function`,
    `${line}generate hook: session.hook is not a function`,
  ])
  await dispose()
  assert.equal(f.disposed(), 0)
})
