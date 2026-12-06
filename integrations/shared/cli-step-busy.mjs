// A step another process kept from running: the binary held past its wait for the run's lock, which that process holds
// (cli/bin/craft/src/run/lock.rs, busy_printed), so nothing of the run was taken. It is no lost step: the driver tells
// the session another process holds the run and to try again, and never runs `craft <kind> recover`, which could mark
// and file a stop on a run that process is moving on. Held to the binary by content/parity/busy-refusal.json.
import { isObject } from './cli-review-step.mjs'
import { harnessRefusal } from './cli-review-refusal.mjs'

/** The exit of a step another process held the run from (`EX_TEMPFAIL`), a run command's too. */
export const BUSY_EXIT = 75

/** @typedef {{ run: string, why: string, kept?: string }} Busy  the run another process holds, why the step could not take it, and what became of the round's observations (integrations/shared/cli-step-noted.mjs, asideStep) */

/**
 * The busy line a step command printed (`{"busy":{"run","why"}}` on stdout, exit 75), null for any other outcome — a
 * harness refusal included, whose command never ran.
 * @param {unknown} got @returns {Busy | null}
 */
export function busyOf(got) {
  if (!isObject(got) || got['exitCode'] !== BUSY_EXIT || harnessRefusal(got) || typeof got['stdout'] !== 'string') return null
  try {
    /** @type {unknown} */
    const v = JSON.parse(got['stdout'])
    const busy = isObject(v) ? v['busy'] : null
    return isObject(busy) && typeof busy['run'] === 'string' && typeof busy['why'] === 'string' ? { run: busy['run'], why: busy['why'] } : null
  } catch {
    return null
  }
}

/**
 * The busy line a step command printed (`got`) as the read of a step that could not be read, so the run's ending
 * answers it as busy (`busy`) and never recovers it; null for any other outcome.
 * @param {unknown} got @returns {{ error: string, busy: Busy } | null}
 */
export function busyRead(got) {
  const busy = busyOf(got)
  return busy ? { error: busy.why, busy } : null
}

/** What a step another process held the run from did: nothing. */
const NOTHING = 'nothing was taken, filed or marked'

/**
 * Why the run ended short: another process holds it, what came of the step (`did`, nothing unless a step before it ran),
 * and how to try again.
 * @param {string} kind @param {Busy} busy @param {string} hint  how to resume the run @param {string} [did]
 * @returns {string}
 */
export const busyText = (kind, busy, hint, did = NOTHING) =>
  `${kind} could not take its step: another process holds the run in ${busy.run} (${busy.why}); ${did} — try again once that process lets the run go.${busy.kept ? ` ${busy.kept}` : ''} ${hint}`
