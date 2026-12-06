// A child session's spend as its 2.x session's totals say it, read from real sessions and from broken ones.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { UNKNOWN, sessionSpend, sumSpends } from './child-spend.ts'

/** @typedef {{ version: string, session: unknown, entries: { type: string, cost?: number }[] }} Observed */
/** @param {string} name @returns {Observed} */
const observed = name => JSON.parse(readFileSync(new URL(`./fixtures/${name}`, import.meta.url), 'utf8'))

// A real child, read through the plugin context by a probe plugin in opencode 2.4.3: a child under a tool call's
// session, prompted to run one shell command and answer — `session.get` once its loop ended, and its context.
const CHILD = observed('child-2.4.3.json')
// A real session of the same opencode's service, read through its API: answered, compacted, answered again.
const COMPACTED = observed('compacted-2.4.3.json')

/** @param {Observed['entries']} entries */
const costIn = entries => entries.filter(e => e.type === 'assistant' || e.type === 'compaction').reduce((sum, e) => sum + (e.cost ?? 0), 0)

test("a real child's totals are its spend, reasoning counted as output, and they are its steps' sum", () => {
  assert.equal(CHILD.version, '2.4.3')
  const spent = sessionSpend(CHILD.session)
  assert.deepEqual(spent.tokens, { input: 4, output: 216, cache_read: 62648, cache_write: 70 })
  assert.ok(Math.abs((spent.cost_usd ?? NaN) - costIn(CHILD.entries)) < 1e-12, String(spent.cost_usd))
  const T = { input: 1, output: 2, reasoning: 3, cache: { read: 4, write: 5 } }
  assert.deepEqual(sessionSpend({ tokens: T, cost: 0.25 }), { tokens: { input: 1, output: 5, cache_read: 4, cache_write: 5 }, cost_usd: 0.25 })
})

test('a compacted session keeps in its totals what its context no longer holds', () => {
  assert.equal(COMPACTED.entries[0]?.type, 'compaction', 'the context starts at the last compaction')
  const spent = sessionSpend(COMPACTED.session)
  assert.deepEqual(spent.tokens, { input: 8, output: 167, cache_read: 64000, cache_write: 29870 })
  assert.ok((spent.cost_usd ?? 0) > costIn(COMPACTED.entries) + 0.003, 'the step before the compaction is counted')
})

test('a total missing or garbled leaves that part unknown, never 0', () => {
  const T = { input: 1, output: 2, reasoning: 3, cache: { read: 4, write: 5 } }
  for (const none of [undefined, null, 'session', 5, [T]]) assert.deepEqual(sessionSpend(none), UNKNOWN, JSON.stringify(none))
  assert.deepEqual(sessionSpend({ tokens: T }), { tokens: { input: 1, output: 5, cache_read: 4, cache_write: 5 }, cost_usd: null })
  assert.deepEqual(sessionSpend({ cost: 1 }), { tokens: null, cost_usd: 1 })
  const broken = [
    { ...T, input: -1 },
    { ...T, output: 1.5 },
    { ...T, reasoning: '3' },
    { ...T, cache: { read: 4 } },
    { ...T, cache: { write: 5, read: Number.MAX_SAFE_INTEGER + 2 } },
    { ...T, output: Number.MAX_SAFE_INTEGER },
    { input: 1, output: 2, cache: { read: 4, write: 5 } },
    null,
    'tokens',
    [1, 2],
  ]
  for (const tokens of broken) assert.equal(sessionSpend({ tokens, cost: 1 }).tokens, null, JSON.stringify(tokens))
  for (const cost of [-0.5, Infinity, NaN, '0.5', null, {}]) assert.equal(sessionSpend({ tokens: T, cost }).cost_usd, null, String(cost))
  assert.equal(
    sessionSpend({ tokens: { input: 0, output: 0, reasoning: 0, cache: { read: 0, write: 0 } }, cost: 0 }).cost_usd,
    0,
    'a zero the host said is kept',
  )
  assert.deepEqual(sessionSpend({ tokens: { input: 0, output: 0, reasoning: 0, cache: { read: 0, write: 0 } } }).tokens, {
    input: 0,
    output: 0,
    cache_read: 0,
    cache_write: 0,
  })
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
