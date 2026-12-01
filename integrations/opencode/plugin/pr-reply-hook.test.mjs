// The OpenCode 2.x side of craft's check before a reply to a pull request (pr-reply-hook.ts; realm @nick/craft, node
// #838): the `execute.before` callback it registers, against a stand-in craft binary (CRAFT_BIN) that records what it
// is asked and answers as told. The decision itself is the binary's (cli/bin/craft/tests/pr_reply_hook.rs).
import { afterAll, test } from 'vitest'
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
 * The callback the plugin registers in the workspace /work, with `env`; the hook names and disposals kept.
 * @param {string} home @param {Record<string, string | undefined>} env
 */
async function registered(home, env) {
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
  const dispose = await hookPrReply(ctx, home, env)
  assert.ok(callback)
  return { check: callback, dispose, log }
}

/** A stand-in binary printing `answer` (exiting `code`), its calls kept. @param {string} answer @param {number} [code] */
async function setup(answer, code = 0) {
  const home = tmp()
  const bin = path.join(home, 'craft')
  writeExecutable(bin, `#!/bin/sh\nprintf '{"args":"%s","input":%s}\\n' "$*" "$(cat)" >> "$HOME/calls"\nprintf '%s\\n' '${answer}'\nexit ${String(code)}\n`)
  const { check } = await registered(home, { CRAFT_BIN: bin, PATH: process.env['PATH'] })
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
  for (const command of ['git push', 'gh pr view 7', 'git commit -m "pr comment"', 'cargo test']) await check(call(command))
  await check({ tool: 'shell', sessionID: 's', input: {} })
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
