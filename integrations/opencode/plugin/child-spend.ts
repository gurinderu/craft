// What a child session spent, as its 2.x session says it once its loop ended: the session's own running totals, `tokens
// {input, output, reasoning, cache {read, write}}` and `cost` in dollars, which count every step and every compaction
// (observed on opencode 2.4.3, fixtures/child-2.4.3.json through the plugin's `session.get`, and
// fixtures/compacted-2.4.3.json; realm @nick/craft, node #904) — never its context, which holds only the entries after
// the last compaction. Numbers only, and none made up: a total missing, or anything but a non-negative number there,
// leaves that part unknown (`null`), never 0 (#892) — the delegation goes on.
import { field } from './host-v1-read.ts'

/** Tokens as the binary's reply line takes them: reasoning counted as output, as `opencode run`'s are. */
export interface Tokens {
  input: number
  output: number
  cache_read: number
  cache_write: number
}

/** A spend, each part `null` when unknown. */
export interface Spend {
  tokens: Tokens | null
  cost_usd: number | null
}

export const UNKNOWN: Spend = { tokens: null, cost_usd: null }

const count = (v: unknown): number | undefined => (typeof v === 'number' && Number.isSafeInteger(v) && v >= 0 ? v : undefined)

function tokensOf(t: unknown): Tokens | null {
  const cache = field(t, 'cache')
  const [input, output, reasoning, read, write] = [
    field(t, 'input'),
    field(t, 'output'),
    field(t, 'reasoning'),
    field(cache, 'read'),
    field(cache, 'write'),
  ].map(count)
  if (input === undefined || output === undefined || reasoning === undefined || read === undefined || write === undefined) return null
  const out = output + reasoning
  return Number.isSafeInteger(out) ? { input, output: out, cache_read: read, cache_write: write } : null
}

const costOf = (c: unknown): number | null => (typeof c === 'number' && Number.isFinite(c) && c >= 0 ? c : null)

/** What the session `session.get` answered spent, by its totals. */
export function sessionSpend(session: unknown): Spend {
  return { tokens: tokensOf(field(session, 'tokens')), cost_usd: costOf(field(session, 'cost')) }
}

function addTokens(a: Tokens, b: Tokens): Tokens | null {
  const sum = { input: a.input + b.input, output: a.output + b.output, cache_read: a.cache_read + b.cache_read, cache_write: a.cache_write + b.cache_write }
  return Object.values(sum).every(Number.isSafeInteger) ? sum : null
}

/** The spends summed, each part known only when every spend knew it; no spend at all is unknown. */
export function sumSpends(spends: readonly Spend[]): Spend {
  const [first, ...rest] = spends
  if (!first) return UNKNOWN
  return rest.reduce<Spend>(
    (sum, s) => ({
      tokens: sum.tokens && s.tokens && addTokens(sum.tokens, s.tokens),
      cost_usd: sum.cost_usd !== null && s.cost_usd !== null ? sum.cost_usd + s.cost_usd : null,
    }),
    first,
  )
}
