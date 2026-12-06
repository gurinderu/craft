// How a run ended whose step a Claude Code driver lost, as the binary decides it (`craft <kind> recover`,
// cli/bin/craft/src/recover.rs; realm @nick/craft, nodes #638, #731): the binary reads the run's status itself, files
// again a finished run's record that did not land, files the INCOMPLETE record of a run it did not finish — the cause
// chosen from what only the driver saw of the lost step — and leaves completion unknown, filing nothing, when the
// status cannot be read. The driver says what it saw and acts on the ending printed; this reads that ending.
import { commandOutput, isObject } from './cli-review-step.mjs'
import { stepText } from './cli-review-step-fields.mjs'

/**
 * The ending `craft <kind> recover` printed: `finished` the step the binary ended the run with; `unread` a review's
 * brief status, the run ended (a review held stopped included, which names no verdict); `unrecorded` a run finished
 * with no step kept to file its record from, or — a triage's or an audit's — whose refile handed out work instead
 * (`why`); a refile that failed is a line of the step's or brief status's `filing.lost`; `stopped` a run
 * the binary did not end — where it stands (a review's `standing`, a triage's or an audit's `phase`; `gateCut` a start
 * cut short during its gate) and what filing its INCOMPLETE record did; `unknown` a lock or a status that could not
 * be had (`failed`, `lock` or `status`, when the binary names it).
 * @typedef {{ ending: 'finished', step: Record<string, unknown> }
 *   | { ending: 'unread', brief: Record<string, unknown> }
 *   | { ending: 'unrecorded', verdict: string, report: string, why?: string }
 *   | { ending: 'stopped', standing: string, phase: string, gateCut: boolean, filed: unknown }
 *   | { ending: 'unknown', failed?: 'lock' | 'status', failure: string }} Recovered
 */

/** Each ending as it is read, null when its fields are off their form. @type {Record<string, (v: Record<string, unknown>) => Recovered | null>} */
const READ = {
  finished: v => (isObject(v['step']) ? { ending: 'finished', step: v['step'] } : null),
  unread: v => (isObject(v['brief']) ? { ending: 'unread', brief: v['brief'] } : null),
  unrecorded: v => ({
    ending: 'unrecorded',
    verdict: stepText(v['verdict']),
    report: stepText(v['report']),
    ...(typeof v['why'] === 'string' ? { why: v['why'] } : {}),
  }),
  stopped: v => ({ ending: 'stopped', standing: stepText(v['standing']), phase: stepText(v['phase']), gateCut: v['gateCut'] === true, filed: v['filed'] }),
  unknown: v => ({
    ending: 'unknown',
    ...(v['failed'] === 'lock' || v['failed'] === 'status' ? { failed: v['failed'] } : {}),
    failure: stepText(v['failure']),
  }),
}

/**
 * The ending a recovery printed, null when its output names none — not read, not JSON, or an ending off its form.
 * @param {unknown} got @returns {Recovered | null}
 */
export function recoveredOf(got) {
  const out = commandOutput(got)
  if ('error' in out) return null
  /** @type {unknown} */
  let v
  try {
    v = JSON.parse(out.stdout)
  } catch {
    return null
  }
  if (!isObject(v)) return null
  const ending = stepText(v['ending'])
  const read = Object.hasOwn(READ, ending) ? READ[ending] : undefined
  return read ? read(v) : null
}
