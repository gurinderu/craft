// Tiered `--models` derivation from the calling session's model for OpenCode runs (binary-run.ts): avoids collapsing
// every sonnet/haiku task onto an opus caller and strips inflated high-thinking variants (`#high`, `#xhigh`, `#max`)
// from auto-derived review tiers. Sibling models are chosen only from the runtime's listed models on the same provider
// so no nonexistent model ID is ever invented; explicit `--models` or `CRAFT_OPENCODE_MODELS` always wins untouched.
import type { ModelRef } from './host.ts'

type Tier = 'opus' | 'sonnet' | 'haiku'

const INFLATED_VARIANTS = new Set(['high', 'xhigh', 'max'])
// Matches `HostKind::OpenCode` in `cli/bin/craft/src/run/args.rs`.
const OPENCODE_MODEL = /^[\w.@-]{1,60}\/[\w.:/@#-]{1,120}$/
const TIER_TOKEN = /(^|[-/_.:])(opus|sonnet|haiku)(?=$|[-/_.:])/i

/** A model formatted for the binary's `--models` flag: `provider/model`, with `#variant` when present. */
const modelName = (m: ModelRef): string => `${m.providerID}/${m.modelID}${m.variant ? `#${m.variant}` : ''}`

/** The caller's model with inflated reasoning variants (`#high`, `#xhigh`, `#max`) stripped. */
export function stripInflatedVariant(m: ModelRef): ModelRef {
  if (!m.variant || !INFLATED_VARIANTS.has(m.variant.toLowerCase())) return m
  return { providerID: m.providerID, modelID: m.modelID }
}

/** The directory-like slash prefix of a model ID (`anthropic/` in `anthropic/claude-opus-4.6`), or `""`. */
function slashPrefix(modelID: string): string {
  const slash = modelID.lastIndexOf('/')
  return slash >= 0 ? modelID.slice(0, slash + 1) : ''
}

/** Numeric version components of a model ID's tail, skipping 8-digit date stamps (`20250929`). */
function versionOf(modelID: string): number[] {
  const tail = modelID.slice(slashPrefix(modelID).length)
  return (tail.match(/\d+/g) ?? []).filter(n => n.length !== 8).map(Number)
}

/** Lexicographic version comparison, missing trailing parts treated as 0. */
function compareVersion(a: readonly number[], b: readonly number[]): number {
  const len = Math.max(a.length, b.length)
  for (let i = 0; i < len; i++) {
    const diff = (a[i] ?? 0) - (b[i] ?? 0)
    if (diff !== 0) return diff
  }
  return 0
}

/** The matched Claude tier segment in `modelID`, or undefined for non-Claude / non-tiered models. */
function matchTier(modelID: string): { tier: Tier; replace: (target: Tier) => string } | undefined {
  const match = TIER_TOKEN.exec(modelID)
  const sep = match?.[1]
  const raw = match?.[2]
  if (match === null || sep === undefined || raw === undefined) return undefined
  const tier = raw.toLowerCase() as Tier
  const start = match.index + sep.length
  return { tier, replace: target => `${modelID.slice(0, start)}${target}${modelID.slice(start + raw.length)}` }
}

/** Validated model IDs on the same provider and slash prefix as `caller`. */
function sameProviderIDs(caller: ModelRef, available: readonly ModelRef[]): string[] {
  const prefix = slashPrefix(caller.modelID)
  const wantClaude = caller.modelID.slice(prefix.length).toLowerCase().includes('claude')
  const seen = new Set<string>()
  for (const m of available) {
    if (m.providerID !== caller.providerID || slashPrefix(m.modelID) !== prefix) continue
    if (wantClaude && !m.modelID.slice(prefix.length).toLowerCase().includes('claude')) continue
    if (OPENCODE_MODEL.test(`${m.providerID}/${m.modelID}`)) seen.add(m.modelID)
  }
  return [...seen]
}

/** Highest-versioned model ID in `ids`, breaking ties lexicographically for determinism. */
function highestVersion(ids: readonly string[]): string | undefined {
  let best: string | undefined
  let bestVer: number[] = []
  for (const id of ids) {
    const ver = versionOf(id)
    if (best === undefined || compareVersion(ver, bestVer) > 0 || (compareVersion(ver, bestVer) === 0 && id > best)) {
      best = id
      bestVer = ver
    }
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
