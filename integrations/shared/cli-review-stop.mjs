// Why the Claude Code driver stopped a run the binary had not finished (realm @nick/craft, node #638): one of a few
// fixed causes, never the stop's own text, which names paths. The binary files the record and turns the cause into its
// `notRun` line, the one its own driver files (content/parity/stop-causes.json,
// cli/crates/craft-review/src/filing/unfinished.rs). For a step the driver lost, the binary chooses the cause itself
// from what only the driver saw of that step — the harness refused it, the usage limit was seen
// (cli/bin/craft/src/unfinished/cause.rs; #731) —: the driver says what it saw, never the cause.
import { STOPPED, commandOutput } from './cli-review-step.mjs'

/** A failed recovery says nothing about the binary's completion (realm @nick/craft, nodes #667, #731). */
export const UNKNOWN_COMPLETION = 'No additional run record was filed by this driver: whether the binary finished the run is unknown.'

/**
 * A recovery command's own refusal or failed exit, with the issued command preserved: the binary's ending was not
 * established, so nothing is filed. An unread answer or the usage limit is no such failure; a failed page is handled
 * by the caller's brief fallback first.
 * @param {unknown} got @param {string} command @returns {{ error: string, harness?: string } | null}
 */
export function recoveryFailure(got, command) {
  const read = commandOutput(got)
  if (!('error' in read)) return null
  if (read.harness !== undefined) return read
  return read.error.startsWith('the command exited ') ? { error: `\`${command}\`: ${read.error}` } : null
}

/** @typedef {'start' | 'limit' | 'rate' | 'harness' | 'step' | 'rounds'} StopCause  why the driver stopped a run, as `craft <kind> unfinished --cause` names it; `rate`, the pace's give-up on the request rate, only the binary chooses (#921) */
/** @typedef {{ harness: boolean, limit: string }} Seen  what only the driver saw of a step it lost: the harness refused its command; the usage limit's text, '' when none was seen */
/**
 * How the record of a run the driver stopped is filed: for a cause the driver names, for a step it lost (`lost`, the
 * binary choosing the cause from what the driver saw), or as the binary's recovery already filed it (`filed`, its
 * answer as `craft <kind> unfinished` prints it).
 * @typedef {{ cause: StopCause } | ({ lost: 'start' | 'step' } & Seen) | { filed: unknown }} Why
 */

/** The words a step carries when the binary held the run on the usage limit (integrations/shared/cli-review-step.mjs). */
const LIMIT = `${STOPPED}usage limit reached`

/** Whether a read stopped on the usage limit's own note. @param {{ error: string, harness?: string }} read @returns {boolean} */
export const limitStop = read => read.harness === undefined && read.error.startsWith(LIMIT)

/**
 * What the driver saw of the lost step `read`: whether the harness refused it, and the usage limit — the one its watch
 * saw (`limit`, '' none), else the one the read itself stopped on.
 * @param {{ error: string, harness?: string }} read @param {string} limit @returns {Seen}
 */
export const seenOf = (read, limit) => ({
  harness: read.harness !== undefined,
  limit: limit || (limitStop(read) ? read.error.slice(`${LIMIT} (`.length, -1) : ''),
})

/**
 * How the answer says the lost step's read once the run stopped on it (realm @nick/craft, node #731): a seen usage
 * limit replaces a lost read, unless the harness refused it — as the binary chooses the record's cause.
 * @param {{ error: string, harness?: string }} read @param {string} limit  the limit the driver saw, '' when none
 * @returns {{ error: string, harness?: string }}
 */
export const stopRead = (read, limit) => (limit && read.harness === undefined ? { error: `${LIMIT} (${limit})` } : read)
