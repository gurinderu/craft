// The shape of a craft run record as the store's readers get it, and which records are a review run's. The craft
// binary writes every record (cli/crates/craft-store); these are what the JavaScript readers that remain share.

/**
 * A run record as a reader gets it from the store (realm @nick/craft, #132): the ONE description every
 * reader shares. Records are parsed JSON written by several engine revisions and by hand, so every field
 * is optional and every leaf is `unknown` until a guard (`isCount`, `costProblem`, a `typeof`) says
 * otherwise; nested objects are typed so the guard has a shape to narrow.
 * @typedef {{ total?: unknown, cacheRead?: unknown, cacheWrite?: unknown, input?: unknown, output?: unknown,
 *   agents?: unknown, skipped?: unknown, partsUnmeasured?: unknown, source?: unknown, rule?: unknown, slice?: unknown }} RecordCost
 * @typedef {{ chained?: unknown, ledgerDegraded?: unknown, journalSourced?: unknown, fpComparable?: unknown,
 *   basisMismatch?: unknown, tombstonesDropped?: unknown, priorRound?: unknown, priorHead?: unknown,
 *   [k: string]: unknown }} RecordReReview
 * @typedef {{ language?: unknown, lenses?: unknown, model?: unknown, maxRounds?: unknown, verifyVotes?: unknown,
 *   size?: unknown, securitySensitive?: unknown, isLibrary?: unknown, [k: string]: unknown }} RecordScout
 * @typedef {{ candidates?: unknown, refuteRate?: unknown, unverified?: unknown, thinned?: unknown,
 *   confirmed?: unknown, [k: string]: unknown }} RecordVerification
 * @typedef {{ agents?: unknown, agentsOf?: 'tasks' | undefined, wallClockMinutes?: unknown, longestStallSeconds?: unknown, [k: string]: unknown }} RecordRuntimeStats  agentsOf: what `agents` counts — 'tasks' on a cli-review record (its task agents only), absent where it counts every agent transcript
 * @typedef {{ dropped?: unknown, dispatched?: unknown, lensesRan?: unknown, [k: string]: unknown }} RecordSurfaceGate
 * @typedef {{ total?: unknown, [k: string]: unknown }} RecordFindings
 * @typedef {{
 *   schemaVersion?: unknown, kind?: unknown, name?: unknown, ts?: unknown, project?: unknown, branch?: unknown,
 *   head?: unknown, base?: unknown, path?: unknown, filesDigest?: unknown, dirty?: unknown, round?: unknown,
 *   partial?: unknown, partialReason?: unknown, nested?: unknown, verdict?: unknown, notRun?: unknown,
 *   gate?: { status?: unknown, [k: string]: unknown } | null, verification?: RecordVerification | null,
 *   lensScope?: unknown, intentDigest?: unknown, specDigest?: unknown, languages?: unknown,
 *   scout?: RecordScout[] | null, criticFollowups?: unknown, optionalPass?: { requested?: unknown } | null,
 *   strict?: unknown, lensRounds?: Array<{ agents?: unknown, [k: string]: unknown }> | null,
 *   cost?: RecordCost | null, reReview?: RecordReReview | null, findings?: RecordFindings | null,
 *   findingsTotal?: unknown, runtime?: unknown, craftVersion?: unknown, workflowEngineRevision?: unknown,
 *   engineRevision?: unknown, runEngineRevision?: unknown, workflowEngineRevisionDisputed?: unknown, runtimeStats?: RecordRuntimeStats | null,
 *   outputTokens?: unknown, outputTokensScope?: unknown, surfaceGate?: RecordSurfaceGate | null, savedByFloor?: unknown,
 *   savedByFloorPremiseHeld?: unknown, harmCap?: { lowered?: unknown } | null, uncoveredFiles?: unknown, dimensions?: unknown,
 *   phases?: unknown, ledger?: unknown, ledgerSource?: unknown, memory?: unknown, [k: string]: unknown
 * }} RunRecord
 */

// What a record's `outputTokens` counts (integrations/shared/run-budget.mjs).
/** The `outputTokensScope` of a record whose `outputTokens` is the turn's pool grown while its engine ran. */
export const TURN_DELTA = 'turn-delta'

// A review run of either driver: craft:review's (`review` — the JS engine's, or the Rust CLI's once it carries the
// name, stamped `driver: 'cli'`) or the CLI's under its interim name (`cli-review`). The readers of the review
// population (external matches) count every one.
/** @param {{ name?: unknown } | null | undefined} r @returns {boolean} */
export function isReviewRun(r) {
  return !!r && (r.name === 'review' || r.name === 'cli-review')
}
