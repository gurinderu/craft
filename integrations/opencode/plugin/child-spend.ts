// What a child session spent, as its 2.x context says it: each assistant entry's `tokens {input, output, reasoning,
// cache {read, write}}` and `cost` in dollars (observed on opencode 2.4.3, fixtures/context-2.4.3-child.json; realm
// @nick/craft, node #904). Numbers only, and none made up: an entry missing either, or holding anything but a
// non-negative number there, leaves that part of the spend unknown (`null`), never 0 (#892) — the delegation goes on.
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
  return { input, output: output + reasoning, cache_read: read, cache_write: write }
}

const costOf = (c: unknown): number | null => (typeof c === 'number' && Number.isFinite(c) && c >= 0 ? c : null)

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

/** What the session whose context entries these are spent: its assistant entries' spends summed. */
export function contextSpend(entries: readonly unknown[]): Spend {
  return sumSpends(
    entries.filter(e => field(e, 'type') === 'assistant').map(e => ({ tokens: tokensOf(field(e, 'tokens')), cost_usd: costOf(field(e, 'cost')) })),
  )
}
