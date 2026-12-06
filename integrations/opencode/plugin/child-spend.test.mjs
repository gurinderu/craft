// A child session's spend as its 2.x context says it, read from a real context and from broken ones.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { UNKNOWN, contextSpend, sumSpends } from './child-spend.ts'

// A real child's context, read through the plugin context's `session.context` by a probe plugin in opencode 2.4.3: a
// child under a tool call's session, prompted to run one shell command and answer — two assistant entries, then idle.
/** @type {{ version: string, entries: unknown[] }} */
const REAL = JSON.parse(readFileSync(new URL('./fixtures/context-2.4.3-child.json', import.meta.url), 'utf8'))

/** @param {unknown} tokens @param {unknown} cost */
const step = (tokens, cost) => ({ type: 'assistant', tokens, cost })
const T = { input: 1, output: 2, reasoning: 3, cache: { read: 4, write: 5 } }

test("a real child's assistant entries are summed, reasoning counted as output", () => {
  assert.equal(REAL.version, '2.4.3')
  const spent = contextSpend(REAL.entries)
  assert.deepEqual(spent.tokens, { input: 4, output: 247, cache_read: 34696, cache_write: 28053 })
  assert.ok(Math.abs((spent.cost_usd ?? NaN) - 0.003977485) < 1e-12, String(spent.cost_usd))
  assert.deepEqual(contextSpend([step(T, 0.25)]), { tokens: { input: 1, output: 5, cache_read: 4, cache_write: 5 }, cost_usd: 0.25 })
})

test('no assistant entry, or one missing or garbling either part, leaves that part unknown, never 0', () => {
  assert.deepEqual(contextSpend([]), UNKNOWN)
  assert.deepEqual(contextSpend([{ type: 'user', tokens: T, cost: 1 }, { type: 'idle' }]), UNKNOWN, 'only assistant entries are read')
  assert.deepEqual(contextSpend([step(T, 1), step(undefined, 1)]), { tokens: null, cost_usd: 2 }, 'one step without tokens')
  assert.deepEqual(contextSpend([step(T, 1), step(T, undefined)]).cost_usd, null, 'one step without a cost')
  const broken = [
    { ...T, input: -1 },
    { ...T, output: 1.5 },
    { ...T, reasoning: '3' },
    { ...T, cache: { read: 4 } },
    { ...T, cache: { write: 5, read: Number.MAX_SAFE_INTEGER + 2 } },
    { input: 1, output: 2, cache: { read: 4, write: 5 } },
    null,
    'tokens',
    [1, 2],
  ]
  for (const tokens of broken) assert.equal(contextSpend([step(tokens, 1)]).tokens, null, JSON.stringify(tokens))
  for (const cost of [-0.5, Infinity, NaN, '0.5', null, {}]) assert.equal(contextSpend([step(T, cost)]).cost_usd, null, String(cost))
  assert.deepEqual(contextSpend([step(T, 0)]).cost_usd, 0, 'a zero the host said is kept')
  assert.deepEqual(contextSpend(/** @type {unknown[]} */ ([null, 5, 'x', step(T, 1)])).cost_usd, 1, 'an entry that is no object is passed over')
})

test('spends sum part by part, each known only when every one knew it; a sum past a safe integer is unknown', () => {
  const a = { tokens: { input: 1, output: 2, cache_read: 3, cache_write: 4 }, cost_usd: 0.5 }
  assert.deepEqual(sumSpends([]), UNKNOWN)
  assert.deepEqual(sumSpends([a]), a)
  assert.deepEqual(sumSpends([a, a]), { tokens: { input: 2, output: 4, cache_read: 6, cache_write: 8 }, cost_usd: 1 })
  assert.deepEqual(sumSpends([a, { tokens: null, cost_usd: 1 }]), { tokens: null, cost_usd: 1.5 })
  assert.deepEqual(sumSpends([{ tokens: null, cost_usd: 1 }, a]), { tokens: null, cost_usd: 1.5 })
  assert.deepEqual(sumSpends([a, { tokens: a.tokens, cost_usd: null }]), { tokens: { input: 2, output: 4, cache_read: 6, cache_write: 8 }, cost_usd: null })
  assert.deepEqual(sumSpends([{ tokens: a.tokens, cost_usd: null }, a]).cost_usd, null)
  for (const part of ['input', 'output', 'cache_read', 'cache_write']) {
    const big = { tokens: { ...a.tokens, [part]: Number.MAX_SAFE_INTEGER }, cost_usd: 0 }
    assert.equal(sumSpends([big, a]).tokens, null, part)
  }
})
