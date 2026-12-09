// The fields of a finished step the `craft` binary prints, each checked and defaulted the one way the review driver
// and the run-record adapter read them (integrations/shared/cli-review-step.mjs, finishedStep): its findings, its stop, its round and
// ledger, what it published and what its lenses yielded.

/** @typedef {import('./cli-review-record.mjs').Finding} Finding */
/** @typedef {import('./cli-review-record.mjs').LedgerRow} LedgerRow */

/** @param {unknown} v @returns {v is Record<string, unknown>} */
export const isObject = v => !!v && typeof v === 'object' && !Array.isArray(v)
/** @param {unknown} v @returns {string} */
export const stepText = v => (typeof v === 'string' ? v : '')
/** @param {unknown} v @returns {string[]} */
export const strings = v => (Array.isArray(v) ? v.filter(x => typeof x === 'string') : [])

/** A finished step's reported findings, as its run record keeps them. @param {unknown} v @returns {Finding[]} */
export const findingsOf = v =>
  (Array.isArray(v) ? v.filter(isObject) : []).map(f => ({
    severity: String(f['severity'] ?? ''),
    file: String(f['file'] ?? ''),
    line: Number.isInteger(f['line']) ? Number(f['line']) : 0,
    title: String(f['title'] ?? ''),
    ruleId: String(f['ruleId'] ?? ''),
    tier: String(f['tier'] ?? ''),
  }))

/**
 * How many unverified Low and Info findings the binary held apart from its report and the file they are in (realm @nick/craft,
 * node #636), null when it held none.
 * @param {unknown} v @returns {{ count: number, file: string } | null}
 */
export const heldOf = v =>
  isObject(v) && Number.isInteger(v['count']) && Number(v['count']) > 0 && typeof v['file'] === 'string' && v['file'].trim()
    ? { count: Number(v['count']), file: v['file'] }
    : null

/**
 * How the pace's give-up on the request rate begins the text of a `limit` stop: the binary's `RATE_GIVE_UP`
 * (cli/crates/craft-step/src/stop.rs), never the account's usage limit (realm @nick/craft, nodes #889, #921).
 */
export const RATE_GIVE_UP = 'the provider kept refusing for its request rate'

/**
 * The binary's stop as the answer says it, as its own `Stop::note` says it — the request rate's give-up in its own
 * words —, '' when the run did not stop.
 * @param {unknown} s @returns {string}
 */
export function stopNoteOf(s) {
  if (!isObject(s) || typeof s['text'] !== 'string' || !s['text']) return ''
  if (s['cause'] === 'limit') return s['text'].startsWith(RATE_GIVE_UP) ? `stopped: ${s['text']}` : `stopped: usage limit reached (${s['text']})`
  return s['cause'] === 'deaths' ? `stopped: ${s['text']}` : ''
}

/**
 * The round of the branch's chain a step is in and what its lenses review — which a pending step names too, so the
 * record of a run stopped short says the round it stood in, not round 1.
 * @param {Record<string, unknown>} v @returns {{ round: number, lensScope: 'delta' | 'full' }}
 */
export const chainOf = v => ({
  round: Number.isInteger(v['round']) && Number(v['round']) > 0 ? Number(v['round']) : 1,
  lensScope: v['lensScope'] === 'delta' ? 'delta' : 'full',
})

/**
 * What the next round of the branch needs from a finished step: its round, its ledger, how it built on the last.
 * A round that reviewed only the fix commits is `delta`, so no reader takes it for coverage of the whole diff at its head.
 * @param {Record<string, unknown>} v @returns {{ round: number, lensScope: 'delta' | 'full', ledger: LedgerRow[] | null, reReview: Record<string, unknown> | null }}
 */
export const roundOf = v => ({
  ...chainOf(v),
  ledger: Array.isArray(v['ledger']) ? v['ledger'].filter(isObject).map(ledgerRowOf) : null,
  reReview: isObject(v['reReview']) ? v['reReview'] : null,
})

/**
 * What a finished step says of publishing on the PR: the sorting, the findings going against memory and what was posted,
 * each null when the binary sent none.
 * @param {Record<string, unknown>} v
 */
export const publicationOf = v => ({
  sorting: isObject(v['sorting']) ? v['sorting'] : null,
  memoryContradictions: isObject(v['memoryContradictions']) ? v['memoryContradictions'] : null,
  prComments: isObject(v['prComments']) ? v['prComments'] : null,
})

/**
 * What a finished step says its lenses yielded and its verification judged, in the engine's record shape: the rows,
 * `[]` when it sent none; the verification and the lens rounds, null when it sent none.
 * @param {Record<string, unknown>} v
 */
export const telemetryOf = v => ({
  dimensions: Array.isArray(v['dimensions']) ? v['dimensions'].filter(isObject) : [],
  verification: isObject(v['verification']) ? v['verification'] : null,
  lensRounds: Array.isArray(v['lensRounds']) ? v['lensRounds'].filter(isObject) : null,
  ...roundYieldOf(v),
})

/**
 * What the lens rounds' yield leaves beside them (realm @nick/craft, node #248): the seeds' yield, the other origins'
 * and their confirmed count, null when the binary sent none.
 * @param {Record<string, unknown>} v
 */
const roundYieldOf = v => {
  const n = v['unattributedConfirmed']
  return {
    seedYield: isObject(v['seedYield']) ? v['seedYield'] : null,
    unattributedYield: isObject(v['unattributedYield']) ? v['unattributedYield'] : null,
    unattributedConfirmed: typeof n === 'number' && Number.isFinite(n) ? n : null,
  }
}

/** One row of the binary's ledger, its fields as strings and its line a number. @param {Record<string, unknown>} r @returns {LedgerRow} */
const ledgerRowOf = r => ({
  file: stepText(r['file']),
  line: Number.isInteger(r['line']) ? Number(r['line']) : 0,
  symbol: stepText(r['symbol']),
  severity: stepText(r['severity']),
  tier: stepText(r['tier']),
  disposition: stepText(r['disposition']) || 'open',
  source: stepText(r['source']),
  ruleId: stepText(r['ruleId']),
  title: stepText(r['title']),
  why: stepText(r['why']),
  ...(stepText(r['toolRule']) ? { toolRule: stepText(r['toolRule']) } : {}),
  ...(Array.isArray(r['sources']) ? { sources: r['sources'] } : {}),
  ...(isObject(r['deferral']) ? { deferral: r['deferral'] } : {}),
})
