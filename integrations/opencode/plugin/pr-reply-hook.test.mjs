// The OpenCode 2.x side of craft's check before a reply to a pull request (pr-reply-hook.ts; realm @nick/craft, node
// #838): the `execute.before` callback it registers, against a stand-in craft binary (CRAFT_BIN) that records what it
// is asked and answers as told. The decision itself is the binary's (cli/bin/craft/tests/pr_reply_hook.rs).
import { afterAll, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { hookPrReply } from './pr-reply-hook.ts'
import { writeExecutable } from '../../shared/write-executable.mjs'

/** @type {string[]} */
const made = []
afterAll(() => {
  for (const dir of made) fs.rmSync(dir, { recursive: true, force: true })
})
const tmp = () => {
  const d = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-oc-reply-')))
  made.push(d)
  return d
}

const DENY = JSON.stringify({
  hookSpecificOutput: { hookEventName: 'PreToolUse', permissionDecision: 'deny', permissionDecisionReason: 'craft: re-review first' },
})

/** @typedef {{ tool: string, sessionID: string, input: Record<string, unknown> }} Call */

/**
 * The callback the plugin registers in the workspace /work, with `env`; the hook names and disposals kept, and what it
 * says for the human on `said`.
 * @param {string} home @param {Record<string, string | undefined>} env @param {unknown[]} [said]
 */
async function registered(home, env, said = []) {
  /** @type {string[]} */
  const log = []
  /** @type {((event: Call) => Promise<void>) | undefined} */
  let callback
  const ctx = /** @type {any} */ ({
    location: { directory: '/work' },
    tool: {
      /** @param {string} name @param {(event: Call) => Promise<void>} cb */
      hook: async (name, cb) => {
        log.push(name)
        callback = cb
        return { dispose: async () => void log.push('disposed') }
      },
    },
  })
  const dispose = await hookPrReply(ctx, home, env, p => void said.push(p))
  assert.ok(callback)
  return { check: callback, dispose, log }
}

/**
 * A stand-in binary printing `answer` (exiting `code`), its calls kept, and what the check says on `said`.
 * @param {string} answer @param {number} [code] @param {unknown[]} [said]
 */
async function setup(answer, code = 0, said = []) {
  const home = tmp()
  const bin = path.join(home, 'craft')
  writeExecutable(bin, `#!/bin/sh\nprintf '{"args":"%s","input":%s}\\n' "$*" "$(cat)" >> "$HOME/calls"\nprintf '%s\\n' '${answer}'\nexit ${String(code)}\n`)
  const { check } = await registered(home, { CRAFT_BIN: bin, PATH: process.env['PATH'] }, said)
  const calls = path.join(home, 'calls')
  /** @returns {{ args: string, input: Record<string, unknown> }[]} */
  const seen = () =>
    fs.existsSync(calls)
      ? fs
          .readFileSync(calls, 'utf8')
          .trim()
          .split('\n')
          .map(l => JSON.parse(l))
      : []
  return { check, seen }
}

/** @param {string} command @param {string} [tool] @param {Record<string, unknown>} [more] @returns {Call} */
const call = (command, tool = 'shell', more = {}) => ({ tool, sessionID: 'ses_1', input: { command, ...more } })

test('a shell call the binary refuses throws its reason; the binary is asked with the PreToolUse input', async () => {
  const { check, seen } = await setup(DENY)
  await assert.rejects(check(call('gh pr comment 7 -b ok', 'shell', { workdir: 'sub' })), { message: 'craft: re-review first' })
  await assert.rejects(check(call('gh api repos/o/r/pulls/7/comments/1/replies -f body=x', 'bash')), /re-review first/)
  await assert.rejects(check(call('gh api repos/o/r/issues/7/comments -f body=x')), /re-review first/)
  await assert.rejects(check(call('gh pr review 7 --approve')), /re-review first/)
  await assert.rejects(check(call('gh pr \\\n  comment 7 -b ok')), /re-review first/)
  await assert.rejects(check(call('gh \\\n  pr comment 7 -b ok')), /re-review first/)
  await assert.rejects(check(call('cd x && /usr/bin/gh\tapi repos/o/r/pulls/7/reviews -f event=COMMENT')), /re-review first/)
  for (const quoted of ['"gh" pr comment 7 -b ok', "gh 'pr' comment 7 -b ok", 'gh "pr" comment 7 -b ok', "gh 'api' repos/o/r/issues/7/comments -f body=x"])
    await assert.rejects(check(call(quoted)), /re-review first/, quoted)
  const first = seen()[0]
  assert.ok(first)
  assert.equal(first.args, 'hook pr-reply --opencode')
  assert.deepEqual(first.input, {
    session_id: 'ses_1',
    cwd: '/work/sub',
    hook_event_name: 'PreToolUse',
    tool_name: 'Bash',
    tool_input: { command: 'gh pr comment 7 -b ok' },
  })
})

test('a pass, a could-not-check line, a deny with no reason or a failing binary', async () => {
  for (const [answer, code] of /** @type {const} */ ([
    ['', 0],
    ['{"systemMessage":"craft: could not check"}', 0],
    ['{"hookSpecificOutput":{"permissionDecision":"allow"}}', 0],
    [DENY, 3],
  ])) {
    const { check, seen } = await setup(answer, code)
    await check(call('gh pr review 7 --approve'))
    assert.equal(seen().length, 1, answer)
  }
  const { check } = await setup('{"hookSpecificOutput":{"permissionDecision":"deny"}}')
  await assert.rejects(check(call('gh pr comment 7')), { message: 'craft: refused' })
})

test('other tools and commands never reach the binary, and an absent binary lets the call run', async () => {
  const { check, seen } = await setup(DENY)
  await check(call('gh pr comment 7', 'write'))
  // Only the command is read: neither the description nor the workdir.
  for (const command of ['git push', 'gh pr view 7', 'git commit -m "pr comment"', 'cargo test', 'ls'])
    await check(call(command, 'shell', { description: 'gh pr comment 7, a review', workdir: 'gh-review' }))
  await check({ tool: 'shell', sessionID: 's', input: {} })
  await check({ tool: 'shell', sessionID: 's', input: { command: 7 } })
  for (const input of [undefined, null, 'gh pr comment 7']) {
    await check(/** @type {any} */ ({ tool: 'shell', sessionID: 's', input }))
    await check(/** @type {any} */ ({ tool: 'read', sessionID: 's', input }))
  }
  // Another tool's input is never read, whatever it holds.
  const untouchable = new Proxy({}, { get: () => assert.fail('read'), has: () => assert.fail('read') })
  await check({ tool: 'read', sessionID: 's', input: untouchable })
  assert.deepEqual(seen(), [])
  const absent = await registered(tmp(), { CRAFT_BIN: '/nonexistent/craft' })
  await absent.check(call('gh pr comment 7'))
})

test('it registers on execute.before where 2.x has the hook, and is a no-op where it has none', async () => {
  const { dispose, log } = await registered(tmp(), {})
  await dispose()
  assert.deepEqual(log, ['execute.before', 'disposed'])
  const none = await hookPrReply(/** @type {any} */ ({ location: { directory: '/w' }, tool: {} }))
  await none()
})

/** A repository whose AGENTS.md has role signs, so the hooks speak there. */
const speaking = () => {
  const repo = tmp()
  fs.mkdirSync(path.join(repo, '.git'))
  fs.writeFileSync(path.join(repo, 'AGENTS.md'), 'Every pull request gets a review.\n')
  return repo
}

test("the binary's could-not-check line is said to the human, logged, and lets the call run", async () => {
  const log = vi.spyOn(console, 'error').mockImplementation(() => {})
  /** @type {unknown[]} */
  const said = []
  const { check } = await setup('{"systemMessage":"craft: could not check this PR reply: gh is not found on PATH."}', 0, said)
  await check(call('gh pr comment 7'))
  await check(call('gh pr comment 7'))
  const line = { sessionID: 'ses_1', line: 'craft: could not check this PR reply: gh is not found on PATH.', done: true }
  assert.deepEqual(said, [line, line], 'each time, as Claude Code says it')
  assert.deepEqual(log.mock.calls, [[line.line], [line.line]])
  log.mockRestore()
})

test('an absent or failing binary is said once per session, and only where the hooks speak', async () => {
  const log = vi.spyOn(console, 'error').mockImplementation(() => {})
  const repo = speaking()
  /** @type {unknown[]} */
  const said = []
  const absent = await registered(tmp(), { CRAFT_BIN: '/nonexistent/craft', PATH: process.env['PATH'] }, said)
  for (const session of ['a', 'a', 'b']) await absent.check({ tool: 'shell', sessionID: session, input: { command: 'gh pr comment 7', workdir: repo } })
  await absent.check({ tool: 'shell', sessionID: 'c', input: { command: 'gh pr comment 7', workdir: tmp() } })
  const gone =
    'craft: could not check this PR reply for a re-review of its fix commits: the craft binary is not on this machine yet; a craft review fetches it.'
  assert.deepEqual(said, [
    { sessionID: 'a', line: gone, done: true },
    { sessionID: 'b', line: gone, done: true },
  ])
  /** @type {unknown[]} */
  const failed = []
  const { check } = await setup(DENY, 3, failed)
  await check(call('gh pr comment 7', 'shell', { workdir: repo }))
  await check(call('gh pr comment 7', 'shell', { workdir: repo }))
  const line = 'craft: could not check this PR reply for a re-review of its fix commits: the craft binary failed.'
  assert.deepEqual(failed, [{ sessionID: 'ses_1', line, done: true }])
  assert.equal(log.mock.calls.length, 3)
  log.mockRestore()
})
