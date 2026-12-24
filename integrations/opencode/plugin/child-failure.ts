// What a failed child's error carries apart from its words, said in the marks the binary reads a provider's refusal by
// (realm @nick/craft, node #639): the provider's status, `status <n>`, as the binary's reader of `opencode run`'s
// events marks it, and each code the provider's body names for its error. The binary decides from them whether the
// refusal is for the account's balance — the run stops — or for a rate or a per-minute quota — it is paced
// (`cli/bin/craft/src/run/provider.rs`, `rate.rs`): without them a delegated 402 or `insufficient_quota` whose words
// name no balance would be paced.

/** The provider's side of a child's error: its HTTP status and the body it answered, as the runtime keeps them. */
export interface ProviderSide {
  status?: number | undefined
  body?: string | undefined
}

// A code said as a mark: one word, so it neither closes the kind nor opens another mark.
const CODE = /^[A-Za-z0-9_.-]+$/

const record = (v: unknown): Record<string, unknown> | undefined =>
  typeof v === 'object' && v !== null && !Array.isArray(v) ? (v as Record<string, unknown>) : undefined

// The error object of a provider's body: a JSON object or a list whose first item is one, its error under `error` or
// at its top; undefined when the body is no such JSON.
function errorOfBody(body: string): Record<string, unknown> | undefined {
  let parsed: unknown
  try {
    parsed = JSON.parse(body)
  } catch {
    return undefined
  }
  const top = record(Array.isArray(parsed) ? (parsed as unknown[])[0] : parsed)
  return record(top?.['error']) ?? top
}

/** The codes a provider's `body` names for its error (`type`, then `code`), each a word, once, `type` left out. */
function codesOf(body: string | undefined, type: string): string[] {
  const error = body ? errorOfBody(body) : undefined
  const codes = [error?.['type'], error?.['code']].filter((c): c is string => typeof c === 'string' && CODE.test(c) && c !== type)
  return [...new Set(codes)]
}

/** What `body` opens with past whitespace, byte-order marks, XML prologs and comments; empty when one is never closed. */
function documentRoot(body: string): string {
  let rest = body.trimStart()
  for (;;) {
    const close = rest.startsWith('<!--') ? '-->' : /^<\?xml/i.test(rest) ? '?>' : undefined
    if (close === undefined) return rest
    const at = rest.indexOf(close, 4)
    if (at < 0) return ''
    rest = rest.slice(at + close.length).trimStart()
  }
}

/**
 * Whether `body` is a page — a proxy's (Cloudflare's challenge, a gateway's 404) answering in the provider's place: after
 * whitespace and a byte-order mark its first character is `<`; JSON never opens so. A document whose root is `<error>` is
 * the provider's own answer. The binary's `stream::is_page` reads it the same way.
 */
export function isPage(body: string | undefined): boolean {
  const text = body ?? ''
  return /^[\s\uFEFF]*</.test(text) && !/^<error(?![\w.:-])/i.test(documentRoot(text))
}

/**
 * The kind a failed child is said by: its runtime type, then `status <n>`, `page` when the body was a proxy's page —
 * no word of the provider on the model, which a model's preflight reads it by (realm @nick/craft, node #923) — and
 * the body's codes, joined by `; `.
 */
export function failureKind(type: string, side: ProviderSide = {}): string {
  const status = Number.isInteger(side.status) && (side.status ?? 0) > 0 ? [`status ${String(side.status)}`] : []
  const page = isPage(side.body) ? ['page'] : []
  return [type, ...status, ...page, ...codesOf(side.body, type)].join('; ')
}
