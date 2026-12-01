import { test } from 'vitest'
import assert from 'node:assert/strict'
import { observeIdentity, responseIdentity } from './child-identity.ts'
import { childTasks } from './review-children.ts'
import { delegation } from '../../shared/craft-run-delegation.mjs'

test('context evidence is scoped to the child, keeps switches and is detached at completion', async () => {
  /** @type {import('./opencode-v2.js').V2ContextHookInput[]} */
  const inputs = []
  /** @type {import('../../shared/craft-run-delegation.mjs').Identity[]} */
  const heard = []
  /** @type {(input: import('./opencode-v2.js').V2ContextHookInput) => void | Promise<void>} */
  let hook = () => {}
  let disposed = 0
  const ctx = /** @type {import('./opencode-v2.js').V2Context} */ (
    /** @type {unknown} */ ({
      session: {
        hook: async (/** @type {string} */ name, /** @type {typeof hook} */ callback) => {
          assert.equal(name, 'context')
          hook = callback
          return {
            dispose: async () => {
              disposed++
            },
          }
        },
      },
    })
  )
  const stop = await observeIdentity(ctx, 'child', value => heard.push(value))
  for (const [sessionID, id] of [
    ['other', 'wrong'],
    ['child', 'first'],
    ['child', 'second'],
  ]) {
    const input = { sessionID: sessionID ?? '', agent: 'actual-agent', model: { providerID: 'host', id: id ?? '', variant: 'high' }, options: {} }
    inputs.push(structuredClone(input))
    await hook(input)
    assert.deepEqual(input, inputs.at(-1), 'observing does not mutate the request')
  }
  assert.deepEqual(
    heard.map(i => i.actual_models),
    [['host/first#high'], ['host/second#high']],
  )
  assert.ok(heard.every(i => i.actual_agent === 'actual-agent'))
  await stop()
  assert.equal(disposed, 1)
})

test('1.x identity comes only from an assistant response, never user configuration', () => {
  /** @type {import('../../shared/craft-run-delegation.mjs').Identity[]} */
  const heard = []
  const onIdentity = (/** @type {import('../../shared/craft-run-delegation.mjs').Identity} */ value) => heard.push(value)
  responseIdentity({ data: { info: { role: 'user', model: { providerID: 'request', modelID: 'wanted' } } } }, onIdentity)
  responseIdentity({ data: { info: { role: 'assistant', providerID: 'host', modelID: 'actual', agent: 'reader' } } }, onIdentity)
  assert.deepEqual(heard, [{ actual_agent: 'reader', actual_models: ['host/actual'], identity_source: 'opencode assistant response' }])
})

test('host identities across child retries reach the delegated reply without becoming the requested model', async () => {
  let attempt = 0
  /** @type {import('./host.ts').Host} */
  const host = {
    directory: '/repo',
    worktree: '/repo',
    sh: async () => '',
    callerModel: async () => undefined,
    runChild: async req => {
      req.onIdentity?.({ actual_models: [`host/${++attempt}`], actual_agent: 'reader', identity_source: 'opencode context request' })
      return attempt === 1 ? '' : 'answer'
    },
  }
  const task = { type: 'task', key: 7, id: 'task', label: 'lens', agent: 'requested-agent', model: 'wanted/model', cwd: '/repo', prompt: 'read' }
  /** @type {string[]} */
  const replies = []
  /** @type {() => void} */
  let resolve = () => {}
  const done = new Promise(yes => {
    resolve = () => yes(undefined)
  })
  const d = delegation(childTasks(host, 'parent'), line => {
    replies.push(line)
    resolve()
  })
  d.heard(task)
  await done
  const result = JSON.parse(replies[0] ?? '{}')
  assert.deepEqual(result, { key: 7, text: 'answer', actual_agent: 'reader', actual_models: ['host/1', 'host/2'], identity_source: 'opencode context request' })
})
