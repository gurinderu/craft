// The OpenCode side of craft's hook at the moment of work: the core (work-hook.ts), driven through the 1.x adapter's
// `chat.message` and `event` (host-v1.ts), against a stand-in craft binary (CRAFT_BIN) that records what it is asked.
// The decision itself is the binary's, held to the Node hooks it replaced by content/parity/hook-cases.json
// (cli/bin/craft/src/hook/role/opencode.rs; realm @nick/craft, node #550). The 2.x adapter's mapping is in
// host-v2.test.mjs.
import { afterAll, test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { v1WorkHooks } from './host-v1.ts'
import { craftAgent, workHook } from './work-hook.ts'
import { writeExecutable } from '../../shared/write-executable.mjs'

/** @type {string[]} */
const made = []
afterAll(() => {
  for (const dir of made) fs.rmSync(dir, { recursive: true, force: true })
})
const tmp = () => {
  const d = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-oc-plugin-')))
  made.push(d)
  return d
}

// Each call's arguments and input as one JSON line; the lines for a prompt that names a review — the prompt alone, up
// to its closing quote, for the input also holds the temporary directory's path (realm @nick/craft, node #1128).
const FAKE = `#!/bin/sh
input=$(cat)
printf '{"args":"%s","input":%s}\\n' "$*" "$input" >> "$CALLS"
prompt=\${input#*'"prompt":"'}
case \${prompt%%'"'*} in *review*) printf 'craft: lines\\n' ;; esac
`

/** @param {Record<string, string>} [env] @param {Set<string>} [engine] */
function setup(env, engine = new Set()) {
  const root = tmp()
  const home = tmp()
  const calls = path.join(home, 'calls')
  const bin = path.join(home, 'craft')
  writeExecutable(bin, FAKE)
  const hooks = v1WorkHooks(workHook(root, engine, home, env ?? { CRAFT_BIN: bin, CALLS: calls, PATH: process.env['PATH'] }))
  // The fakes carry only the fields the hook reads.
  const message = /** @type {(input: any, output: any) => Promise<void>} */ (hooks['chat.message'])
  const event = /** @type {(input: any) => Promise<void>} */ (hooks.event)
  /** @returns {{ args: string, input: Record<string, unknown> }[]} */
  const seen = () =>
    fs.existsSync(calls)
      ? fs
          .readFileSync(calls, 'utf8')
          .trim()
          .split('\n')
          .map(l => JSON.parse(l))
      : []
  return { root, home, message, event, seen }
}

/** A message's output as chat.message receives it. @param {string} session @param {string} text */
const output = (session, text) => ({ message: {}, parts: [{ id: 'prt_1', sessionID: session, messageID: 'msg_1', type: 'text', text }] })

test('a message goes to `craft hook opencode-message`, and the lines it prints become one synthetic part', async () => {
  const { root, message, seen } = setup()
  const out = output('s1', 'review the branch')
  await message({ sessionID: 's1', agent: 'build' }, out)
  assert.deepEqual(
    { ...out.parts[1], text: undefined },
    { id: 'prt_1-craft', sessionID: 's1', messageID: 'msg_1', type: 'text', text: undefined, synthetic: true },
  )
  assert.equal(out.parts[1]?.['text'], 'craft: lines')
  const quiet = output('s1', 'write the parser')
  await message({ sessionID: 's1' }, quiet)
  assert.equal(quiet.parts.length, 1, 'nothing printed, nothing added')
  assert.deepEqual(seen(), [
    { args: 'hook opencode-message', input: { prompt: 'review the branch', session: 's1', cwd: root, placeable: true, agent: 'build' } },
    { args: 'hook opencode-message', input: { prompt: 'write the parser', session: 's1', cwd: root, placeable: true } },
  ])
})

test("craft's own agents are never asked, a top-level session's as a subagent's; a person's agent reaches the binary on every message (realm @nick/craft, node #940)", async () => {
  const { root, message, seen } = setup()
  const task = output('task', 'review this diff')
  await message({ sessionID: 'task', agent: 'review-task' }, task)
  assert.equal(task.parts.length, 1, 'nothing added')
  await message({ sessionID: 'person', agent: 'build' }, output('person', 'review it'))
  const home = tmp()
  const bin = path.join(home, 'craft')
  writeExecutable(bin, FAKE)
  const calls = path.join(home, 'calls')
  const work = workHook(root, new Set(), home, { CRAFT_BIN: bin, CALLS: calls, PATH: process.env['PATH'] })
  work.sessionCreated('lens', undefined, 'rust-reviewer')
  work.sessionCreated('child', 'p', 'rust-miri')
  work.sessionCreated('recall', undefined, 'memory-recall')
  work.sessionCreated('top', undefined, 'build')
  work.sessionCreated('plain', undefined, undefined)
  await work.message('lens', 'review it', undefined, () => true)
  await work.message('child', 'review it', undefined, () => true)
  await work.message('recall', 'recall the memory', undefined, () => true)
  await work.message('top', 'review it', undefined, () => true)
  await work.message('top', 'review it', 'plan', () => true)
  await work.message('plain', 'review it', undefined, () => true)
  // A deleted session is forgotten: the map holds no entry past it, so its id is a stranger's again.
  work.sessionCreated('gone', undefined, 'review-task')
  work.sessionDeleted('gone')
  await work.message('gone', 'review it', undefined, () => true)
  const v2 = fs
    .readFileSync(calls, 'utf8')
    .trim()
    .split('\n')
    .map(l => /** @type {{ input: Record<string, unknown> }} */ (JSON.parse(l)).input)
  assert.deepEqual(
    seen().map(c => [c.input['session'], c.input['agent']]),
    [['person', 'build']],
  )
  assert.deepEqual(
    v2.map(i => [i['session'], i['agent'], i['parent']]),
    [
      ['top', 'build', undefined],
      ['top', 'plan', undefined],
      ['plain', undefined, undefined],
      ['gone', undefined, undefined],
    ],
  )
})

test("the memory recall's agent is craft's own: the hook never speaks to it, by name only", () => {
  assert.equal(craftAgent('memory-recall'), true)
  for (const near of ['memory-recall-2', 'memory', 'Memory-Recall', '']) assert.equal(craftAgent(near), false, near)
  assert.equal(craftAgent(undefined), false)
})

// The agents the OpenCode delivery ships are exactly the plugin's own (realm @nick/craft, node #940): each of them, and
// of the binary's list of craft's agents (cli/bin/craft/src/hook/role/work.rs, held to every delivery's agents by its
// own test), is craft's own to the plugin exactly when this delivery ships it — a Claude Code agent of the same name is
// a user's here.
test("the plugin's own agents are the agents its delivery ships, of the binary's list", () => {
  const shipped = fs
    .readdirSync(new URL('../agents/', import.meta.url))
    .filter(f => f.endsWith('.md'))
    .map(f => f.slice(0, -'.md'.length))
  assert.ok(shipped.length >= 6, String(shipped))
  const work = fs.readFileSync(new URL('../../../cli/bin/craft/src/hook/role/work.rs', import.meta.url), 'utf8')
  const list = work.match(/const CRAFT_AGENTS: \[&str; \d+\] = \[([^\]]*)\]/)?.[1]
  assert.ok(list != null, 'the binary names its list')
  const binary = [...list.matchAll(/"([^"]+)"/g)].map(m => String(m[1]))
  for (const name of shipped) assert.ok(binary.includes(name), `the binary's list holds ${name}`)
  for (const name of new Set([...shipped, ...binary])) assert.equal(craftAgent(name), shipped.includes(name), name)
})

test("a subagent session's first message carries its parent and agent, later ones and engine sessions are not asked", async () => {
  const { root, message, event, seen } = setup(undefined, new Set(['engine']))
  await event({ event: { type: 'session.created', properties: { info: { id: 'c', parentID: 'p' } } } })
  await event({ event: { type: 'session.created', properties: { info: { id: 'top' } } } })
  const first = output('c', 'review the parser')
  await message({ sessionID: 'c', agent: 'general' }, first)
  assert.equal(first.parts.length, 2)
  await message({ sessionID: 'c', agent: 'general' }, output('c', 'review it'))
  await message({ sessionID: 'engine', agent: 'rust-reviewer' }, output('engine', 'review this diff'))
  await message({ sessionID: 'top' }, output('top', 'review it'))
  await event({ event: { type: 'session.compacted', properties: { sessionID: 'p' } } })
  assert.deepEqual(seen(), [
    { args: 'hook opencode-message', input: { prompt: 'review the parser', session: 'c', cwd: root, placeable: true, parent: 'p', agent: 'general' } },
    { args: 'hook opencode-message', input: { prompt: 'review it', session: 'top', cwd: root, placeable: true } },
    { args: 'hook opencode-compacted', input: { session: 'p', cwd: root } },
  ])
})

test('a message with nothing to build the part on is asked as not placeable, and bad input never throws', async () => {
  const { message, event, seen } = setup()
  const odd = { message: {}, parts: [{ type: 'text', text: 'review it' }] }
  await message({ sessionID: 's' }, odd)
  assert.equal(odd.parts.length, 1)
  assert.equal(seen().at(-1)?.input['placeable'], false)
  await message({ sessionID: 's' }, null)
  await event({ event: null })
})

test("the binary's lines are delivered as standing lines", async () => {
  const home = tmp()
  const bin = path.join(home, 'craft')
  writeExecutable(bin, FAKE)
  const work = workHook(tmp(), new Set(), home, { CRAFT_BIN: bin, CALLS: path.join(home, 'calls'), PATH: process.env['PATH'] })
  /** @type {unknown[]} */
  const got = []
  await work.message('s1', 'review the branch', undefined, (text, once) => {
    got.push([text, once])
    return true
  })
  assert.deepEqual(got, [['craft: lines', false]])
})

test('a binary that fails says nothing', async () => {
  const home = tmp()
  const bin = path.join(home, 'craft')
  writeExecutable(bin, '#!/bin/sh\necho broken\nexit 3\n')
  const hooks = v1WorkHooks(workHook(tmp(), new Set(), home, { CRAFT_BIN: bin }))
  const out = output('s1', 'review the branch')
  await /** @type {(input: any, output: any) => Promise<void>} */ (hooks['chat.message'])({ sessionID: 's1' }, out)
  assert.equal(out.parts.length, 1)
})
