// The reply line a delegated task's child gives the binary, held to reply-line-cases.json — the file the binary's tests
// read the same lines from (`cli/bin/craft/src/run/delegate_tests.rs`), so the names the plugin writes (`key`, the
// identity, `tokens`, `cost_usd`) are the names the binary reads.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { readFile } from 'node:fs/promises'
import os from 'node:os'
import { delegation } from '../../shared/craft-run-delegation.mjs'
import { childTasks } from './review-children.ts'

/**
 * @typedef {{ actual_agent?: string, actual_models?: string[], identity_source: string }} Identity
 * @typedef {{ name: string, child: { text: string, identity?: Identity, spend?: import('./child-spend.ts').Spend }, line: string }} Case
 */

test('each case of reply-line-cases.json is the line the plugin writes for what its child said', async () => {
  /** @type {Case[]} */
  const cases = JSON.parse(await readFile(new URL('./reply-line-cases.json', import.meta.url), 'utf8'))
  assert.equal(cases.length, 5)
  for (const c of cases) {
    /** @type {import('./host.ts').Host} */
    const host = {
      directory: os.tmpdir(),
      worktree: os.tmpdir(),
      sh: () => Promise.resolve(''),
      callerModel: () => Promise.resolve(undefined),
      runChild: req => {
        if (c.child.identity) req.onIdentity?.(c.child.identity)
        if (c.child.spend) req.onSpend?.(c.child.spend)
        return Promise.resolve(c.child.text)
      },
    }
    /** @type {string[]} */
    const lines = []
    const d = delegation(childTasks(host, 'ses_caller'), line => lines.push(line))
    d.heard({ type: 'task', key: 1, id: 't1', label: 'lens a', agent: 'review-task', model: null, cwd: '/wt', prompt: 'p' })
    await new Promise(resolve => setTimeout(resolve, 0))
    assert.deepEqual(lines, [c.line], c.name)
  }
})
