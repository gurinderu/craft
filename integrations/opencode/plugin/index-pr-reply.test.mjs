// The 2.x entry's registration of the pr-reply check (pr-reply-hook.ts; realm @nick/craft, node #838): registered on
// `execute.before` where 2.x has the hook, its lines for the human on the review footer's one channel, a host that
// refuses the hook keeping the plugin, and its disposal neither skipped nor skipping the rest.
import { afterEach, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import craft from './index.ts'
import { writeExecutable } from '../../shared/write-executable.mjs'

afterEach(() => {
  vi.restoreAllMocks()
  vi.unstubAllEnvs()
})

/**
 * A 2.x context whose every registration logs its name and its disposal; `hook` is its `tool.hook`, `rpc` whether it
 * has `ctx.rpc`, whose emits are kept.
 * @param {((name: string, cb: unknown) => Promise<{ dispose(): Promise<void> }>) | undefined} hook @param {boolean} rpc
 */
function host(hook, rpc) {
  /** @type {string[]} */
  const log = []
  /** @type {unknown[]} */
  const emitted = []
  /** @param {string} name */
  const registration = name => ({ dispose: () => Promise.resolve(void log.push(`disposed ${name}`)) })
  const ctx = /** @type {any} */ ({
    app: { version: '2.2.7' },
    location: { directory: '/repo', project: { directory: '/root' } },
    tool: {
      transform: async (/** @type {(editor: { add(definition: unknown): void }) => void} */ edit) => {
        edit({ add() {} })
        return registration('tools')
      },
      ...(hook ? { hook } : {}),
    },
    session: { hook: async (/** @type {string} */ name) => registration(name) },
    event: {
      subscribe: () => ({
        [Symbol.asyncIterator]: () => ({
          next: () => Promise.resolve({ done: true, value: undefined }),
          return: () => Promise.resolve({ done: true, value: undefined }),
        }),
      }),
    },
    ...(rpc
      ? {
          rpc: {
            register: async (/** @type {{ id: string }} */ def) => {
              log.push(`rpc ${def.id}`)
              return {
                ...registration('rpc'),
                events: { emit: async (/** @type {string} */ name, /** @type {unknown} */ data) => void emitted.push([name, data]) },
              }
            },
          },
        }
      : {}),
  })
  vi.spyOn(console, 'error').mockImplementation(() => {})
  return { ctx, log, emitted, registration }
}

test('a 2.x with tool.hook gets the check on execute.before, and the disposer disposes it with the rest', async () => {
  /** @type {unknown} */
  let check
  const h = host(async (name, cb) => {
    h.log.push(name)
    check = cb
    return h.registration('execute.before')
  }, false)
  const dispose = await craft.setup(h.ctx)
  assert.ok(h.log.includes('execute.before'), h.log.join(', '))
  assert.equal(typeof check, 'function')
  await dispose()
  assert.ok(h.log.includes('disposed execute.before'), h.log.join(', '))
})

test('a host whose tool.hook rejects still sets the plugin up', async () => {
  const h = host(() => Promise.reject(new Error('no such hook')), false)
  const dispose = await craft.setup(h.ctx)
  await dispose()
  assert.ok(h.log.includes('disposed tools'), h.log.join(', '))
})

test('a pr-reply disposer that rejects skips none of the others, and the disposer rejects with it', async () => {
  const h = host(async () => ({ dispose: () => Promise.reject(new Error('gone')) }), true)
  const dispose = await craft.setup(h.ctx)
  await assert.rejects(dispose(), /gone/)
  for (const name of ['context', 'compaction', 'generate', 'tools', 'prompt', 'rpc']) {
    assert.ok(h.log.includes(`disposed ${name}`), `${name}: ${h.log.join(', ')}`)
  }
})

test("the check's line for the human goes out on the review footer's one channel", async () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-oc-entry-'))
  const bin = path.join(dir, 'craft')
  writeExecutable(bin, `#!/bin/sh\ncat >/dev/null\nprintf '%s\\n' '{"systemMessage":"craft: could not check: gh failed."}'\n`)
  vi.stubEnv('CRAFT_BIN', bin)
  /** @type {any} */
  let check
  const h = host(async (_name, cb) => {
    check = cb
    return h.registration('execute.before')
  }, true)
  const dispose = await craft.setup(h.ctx)
  await check({ tool: 'shell', sessionID: 'ses_9', input: { command: 'gh pr comment 7 -b ok' } })
  assert.deepEqual(h.emitted, [['progress', { sessionID: 'ses_9', line: 'craft: could not check: gh failed.', done: true }]])
  assert.equal(h.log.filter(l => l === 'rpc craft.review').length, 1, 'one channel, registered once')
  await dispose()
  assert.equal(h.log.filter(l => l === 'disposed rpc').length, 1, 'disposed once')
  fs.rmSync(dir, { recursive: true, force: true })
})
