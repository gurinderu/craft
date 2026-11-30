// Why the Claude Code driver stopped a run the binary had not finished (realm @nick/craft, node #638): one of a few
// fixed causes, never the stop's own text, which names paths. The binary files the record and turns the cause into its
// `notRun` line, the one its own driver files (content/parity/stop-causes.json,
// cli/crates/craft-review/src/filing/unfinished.rs).
import { commandOutput } from './cli-review-step.mjs'

/** A failed recovery says nothing about the binary's completion (realm @nick/craft, nodes #667, #731). */
export const UNKNOWN_COMPLETION = 'No additional run record was filed by this driver: whether the binary finished the run is unknown.'

/**
 * A status command's own refusal or failed exit, with the issued command preserved. An unread answer or the usage
 * limit keeps the lost-step path; a failed page is handled by the caller's brief fallback first.
 * @param {unknown} got @param {string} command @returns {{ error: string, harness?: string } | null}
 */
export function recoveryFailure(got, command) {
  const read = commandOutput(got)
  if (!('error' in read)) return null
  if (read.harness !== undefined) return read
  return read.error.startsWith('the command exited ') ? { error: `\`${command}\`: ${read.error}` } : null
}

/** @typedef {'start' | 'limit' | 'harness' | 'step' | 'rounds'} StopCause  why the driver stopped a run, as `craft <kind> unfinished --cause` names it */

/** The words a step carries when the binary held the run on the usage limit (integrations/shared/cli-review-step.mjs). */
const LIMIT = 'stopped: usage limit reached'

/**
 * The failed read after recovery found no binary ending (realm @nick/craft, node #731).
 * @param {{ error: string, harness?: string }} read @param {string} limit  the limit the driver saw, '' when none
 * @returns {{ error: string, harness?: string }}
 */
export const stopRead = (read, limit) => (limit && read.harness === undefined ? { error: `${LIMIT} (${limit})` } : read)

/**
 * The cause of a stop on a read that failed: the harness's refusal, the usage limit, or else `otherwise`.
 * @param {{ error: string, harness?: string }} read @param {StopCause} otherwise @returns {StopCause}
 */
export function stopCause(read, otherwise) {
  if (read.harness !== undefined) return 'harness'
  return read.error.startsWith(LIMIT) ? 'limit' : otherwise
}
