// The child-run unit: a child marked as the engine's only while it runs.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { ENGINE_SESSIONS, SESSION_TITLES, runChildSession } from './child-run.ts'

/** @param {(req: import('./host.ts').ChildRequest, n: number) => Promise<string>} answer */
function fakeHost(answer) {
  let n = 0
  /** @type {boolean[]} */
  const marked = []
  /** @type {(string | undefined)[]} */
  const titles = []
  const host = {
    directory: '',
    worktree: '',
    sh: () => Promise.resolve(''),
    callerModel: () => Promise.resolve(undefined),
    runChild: async (/** @type {import('./host.ts').ChildRequest} */ req) => {
      const id = `ses_${n}`
      req.onSession?.(id)
      marked.push(ENGINE_SESSIONS.has(id))
      titles.push(SESSION_TITLES.get(id))
      return answer(req, n++)
    },
  }
  return { host, marked, titles, calls: () => n }
}

test("a child is the engine's while it runs and forgotten when it ends, even when it fails", async () => {
  const ok = fakeHost(() => Promise.resolve('done'))
  assert.equal(await runChildSession(ok.host, { title: 'craft review: scout:rust', agent: '', prompt: 'p' }), 'done')
  const bad = fakeHost(() => Promise.reject(new Error('boom')))
  await assert.rejects(runChildSession(bad.host, { title: 'craft review: verify:a.rs:1#c1', agent: '', prompt: 'p' }), /boom/)
  assert.deepEqual([...ok.marked, ...bad.marked], [true, true])
  assert.deepEqual([...ok.titles, ...bad.titles], ['craft review: scout:rust', 'craft review: verify:a.rs:1#c1'])
  assert.equal(ENGINE_SESSIONS.size, 0)
  assert.equal(SESSION_TITLES.size, 0)
})
