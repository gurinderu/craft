// Tiered `--models` derivation from the calling session's model for OpenCode runs (binary-run.ts): avoids collapsing
// every sonnet/haiku task onto an opus caller and strips inflated high-thinking variants (`#high`, `#xhigh`, `#max`)
// from auto-derived review tiers. Sibling models are chosen only from the runtime's listed models on the same provider
// so no nonexistent model ID is ever invented; explicit `--models` or `CRAFT_OPENCODE_MODELS` always wins untouched.
import type { ModelRef } from './host.ts'

type Tier = 'opus' | 'sonnet' | 'haiku'

const INFLATED_VARIANTS = new Set(['high', 'xhigh', 'max'])
// Matches `HostKind::OpenCode` in `cli/bin/craft/src/run/args.rs`.
const OPENCODE_MODEL = /^[\w.@-]{1,60}\/[\w.:/@#-]{1,120}$/
const TIER_TOKEN = /(^|[-/_.:@])(opus|sonnet|haiku)(?=$|[-/_.:@])/i
const DOT_PREFIX = /^(?:(?![^.]*(?:claude|opus|sonnet|haiku))[a-z][a-z0-9_-]*\.)+(?=[a-z])/i
const CANONICAL_TAIL = /^(?:claude[-_.]?)?(?:\d+(?:[-_.]\d+)*[-_.])?(?:opus|sonnet|haiku)(?:[-_.@](?:v\d+(?::\d+)?|\d+(?:[-_.]\d+)*))*$/i
const VERSION_PART = /(?:^|[-_.@])(\d+)(?=$|[-_.@:])/g
const DATE_STAMP = /(?:^|[-_.@])(\d{8})(?=$|[-_.@:])/g

/** A model formatted for the binary's `--models` flag: `provider/model`, with `#variant` when present. */
const modelName = (m: ModelRef): string => `${m.providerID}/${m.modelID}${m.variant ? `#${m.variant}` : ''}`

/** The caller's model with inflated reasoning variants (`#high`, `#xhigh`, `#max`) stripped. */
export function stripInflatedVariant(m: ModelRef): ModelRef {
  if (!m.variant || !INFLATED_VARIANTS.has(m.variant.toLowerCase())) return m
  return { providerID: m.providerID, modelID: m.modelID }
}

/** Leading slash and dot-region/vendor prefix (`anthropic/`, `eu.anthropic.`), or `""`. */
function modelPrefix(modelID: string): string {
  const slash = modelID.lastIndexOf('/')
  const afterSlash = slash >= 0 ? slash + 1 : 0
  const dot = DOT_PREFIX.exec(modelID.slice(afterSlash))
  return modelID.slice(0, afterSlash + (dot?.[0].length ?? 0))
}

const tailOf = (modelID: string): string => modelID.slice(modelPrefix(modelID).length)

/** Numeric version components of a model ID's tail, skipping 8-digit date stamps (`20250929`). */
const versionOf = (modelID: string): number[] =>
  [...tailOf(modelID).matchAll(VERSION_PART)]
    .map(m => m[1] ?? '')
    .filter(n => n.length !== 8)
    .map(Number)

/** Trailing 8-digit date stamp in a model ID's tail (`20250929`), or 0 when undated. */
const dateOf = (modelID: string): number => Number([...tailOf(modelID).matchAll(DATE_STAMP)].at(-1)?.[1] ?? 0)

/** Whether a model ID's tail is a canonical unsuffixed name (not `:thinking`, `-thinking`, `:free`, `:beta`, etc.). */
const isCanonical = (modelID: string): boolean => CANONICAL_TAIL.test(tailOf(modelID))

/** Lexicographic version comparison, missing trailing parts treated as 0. */
function compareVersion(a: readonly number[], b: readonly number[]): number {
  const len = Math.max(a.length, b.length)
  for (let i = 0; i < len; i++) {
    const diff = (a[i] ?? 0) - (b[i] ?? 0)
    if (diff !== 0) return diff
  }
  return 0
}

/** Compare 8-digit dates of equal-version candidates: undated canonical alias beats dated; newer date beats older. */
function compareDate(a: string, b: string): number {
  const dateA = dateOf(a)
  const dateB = dateOf(b)
  if (dateA === dateB) return 0
  if (dateA === 0) return 1
  if (dateB === 0) return -1
  return dateA - dateB
}

/** Compare two candidate IDs; positive means `a` is preferred over `b`. */
function compareCandidate(a: string, b: string): number {
  const ver = compareVersion(versionOf(a), versionOf(b))
  if (ver !== 0) return ver
  const canon = Number(isCanonical(a)) - Number(isCanonical(b))
  if (canon !== 0) return canon
  const date = compareDate(a, b)
  if (date !== 0) return date
  if (a.length !== b.length) return b.length - a.length
  return a > b ? 1 : a < b ? -1 : 0
}

/** The matched Claude tier segment in `modelID`'s tail, or undefined for non-tiered models. */
function matchTier(modelID: string): { tier: Tier; replace: (target: Tier) => string } | undefined {
  const offset = modelPrefix(modelID).length
  const match = TIER_TOKEN.exec(modelID.slice(offset))
  const sep = match?.[1]
  const raw = match?.[2]
  if (match === null || sep === undefined || raw === undefined) return undefined
  const tier = raw.toLowerCase() as Tier
  const start = offset + match.index + sep.length
  return { tier, replace: target => `${modelID.slice(0, start)}${target}${modelID.slice(start + raw.length)}` }
}

/** Validated model IDs on the same provider, namespace/region prefix, and Claude family as `caller`. */
function sameProviderIDs(caller: ModelRef, available: readonly ModelRef[]): string[] {
  const prefix = modelPrefix(caller.modelID)
  const wantClaude = caller.modelID.slice(prefix.length).toLowerCase().includes('claude')
  const seen = new Set<string>()
  for (const m of available) {
    if (m.providerID !== caller.providerID || modelPrefix(m.modelID) !== prefix) continue
    const candHasClaude = m.modelID.slice(prefix.length).toLowerCase().includes('claude')
    if (candHasClaude !== wantClaude) continue
    if (OPENCODE_MODEL.test(`${m.providerID}/${m.modelID}`)) seen.add(m.modelID)
  }
  return [...seen]
}

/** Highest-versioned model ID in `ids`, preferring canonical unsuffixed IDs and newer dated snapshots. */
function highestVersion(ids: readonly string[]): string | undefined {
  let best: string | undefined
  for (const id of ids) {
    if (best === undefined || compareCandidate(id, best) > 0) best = id
  }
  return best
}

/** Pick the best verified sibling model ID for `target` on the caller's provider, or undefined if none exists. */
function pickSibling(caller: ModelRef, exact: string, target: Tier, pool: readonly string[]): string | undefined {
  if (pool.includes(exact)) return exact
  const matching = pool.filter(id => matchTier(id)?.tier === target)
  if (matching.length === 0) return undefined
  const callerVer = versionOf(caller.modelID)
  if (callerVer.length === 0) return highestVersion(matching)
  const atOrBelow = matching.filter(id => compareVersion(versionOf(id), callerVer) <= 0)
  return highestVersion(atOrBelow.length > 0 ? atOrBelow : matching)
}

/**
 * The `--models` value for a run without explicit `--models` / `CRAFT_OPENCODE_MODELS`: a tiered
 * `opus=...,sonnet=...,haiku=...` mapping when verified cheaper siblings exist on the caller's provider (never
 * upgrading above the caller's tier and never inventing unlisted model IDs), else the caller's own model. Inflated
 * variants (`#high`, `#xhigh`, `#max`) are stripped from derived tiers.
 */
export function tierSpec(caller: ModelRef, available: readonly ModelRef[] = []): string {
  const base = stripInflatedVariant(caller)
  const baseName = modelName(base)
  const matched = matchTier(caller.modelID)
  if (!matched || matched.tier === 'haiku') return baseName
  const pool = sameProviderIDs(caller, available)
  if (pool.length === 0) return baseName
  const ref = (id: string | undefined) => (id ? `${caller.providerID}/${id}` : undefined)
  const sonnet = matched.tier === 'opus' ? (ref(pickSibling(caller, matched.replace('sonnet'), 'sonnet', pool)) ?? baseName) : baseName
  const haiku = ref(pickSibling(caller, matched.replace('haiku'), 'haiku', pool)) ?? sonnet
  if (baseName === sonnet && sonnet === haiku) return baseName
  return `opus=${baseName},sonnet=${sonnet},haiku=${haiku}`
}
