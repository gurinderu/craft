// What a review's driver does with the ending the binary's recovery of a lost step printed (`craft review recover`,
// read by integrations/shared/cli-step-recover.mjs; realm @nick/craft, node #731), for the driver's answer
// (integrations/shared/cli-review-steps.mjs, recovered): a run the binary ended answered by its finished step or brief
// status, one it holds stopped standing where it stopped with its stop's own words, one finished with no step kept
// unrecorded, one it did not end standing where it says, its record filed by the binary.
import { finishedStep, isObject } from './cli-review-step.mjs'
import { briefOf, unrecordedWhy } from './cli-review-ended.mjs'
import { stopNoteOf, strings } from './cli-review-step-fields.mjs'
import { oneLine } from './cli-review-findings.mjs'

/** @typedef {import('./cli-review-step.mjs').Finished} Finished @typedef {import('./cli-review-ended.mjs').Brief} Brief */
/** @typedef {import('./cli-review-stop.mjs').Why} Why */
/** @typedef {{ log: (message: string) => void }} Logs */
/** @typedef {{ heard: (step: import('./cli-review-step.mjs').Step) => void, told: (lines: string[]) => void }} Hears */
/**
 * @typedef {{ finished: Finished } | { unrecorded: string } | { standing: string, why: Why, stop?: string } | { unread: Brief } | { failed: string } | { busy: import('./cli-step-busy.mjs').Busy, after?: boolean }} Recovery
 * standing: where the run the binary did not end stands ('' unsaid), how its record is filed, and the binary's own words
 * for its stop when it holds it stopped; busy: another process held the run's lock past the wait, so the recovery
 * never ran (cli/bin/craft/src/recover/lock.rs); after: held only from its brief ask, after a first ask that ran
 */

/**
 * The run as the binary's recovery says it ended, null when it printed none or its ending is off its form.
 * @param {Logs} sb @param {Hears} recorder @param {import('./cli-step-recover.mjs').Recovered | null} v
 * @returns {Recovery | null}
 */
export function endedAs(sb, recorder, v) {
  if (!v) return null
  if (v.ending === 'finished') return finishedAs(sb, recorder, v.step)
  if (v.ending === 'unread') return unreadAs(sb, recorder, v.brief) ?? heldAs(sb, recorder, v.brief)
  if (v.ending === 'unrecorded') return { unrecorded: unrecordedWhy(v) }
  if (v.ending === 'stopped') return { standing: v.standing, why: { filed: v.filed } }
  return { failed: v.failure }
}

/** Why a held run's stop record stands unfiled, said as a write that did not land. The binary holds a run stopped only
 * when it kept the step it stopped on (`filing.kept`), and a resume files that step's record again. */
const HELD_UNFILED = "the run record — the record of the run's stop did not land; a resume files it again"
/** A held run whose filing attempted no record, said as a finished run's is (cli-review-record.mjs, settledNotes). */
const HELD_NONE = 'the run record — the craft binary attempted no record'
/** A held run whose brief status carries no filing at all, said as a finished run's is (settledNotes). */
const HELD_UNREPORTED = 'the run record — the craft binary reported no telemetry write'

/**
 * A run the binary holds stopped, read only by its brief status, which names no verdict of its own: it stands where
 * it stopped, to be resumed, in its stop's own words when the brief status says them, and nothing is filed again — its
 * stop's record is the binary's, said as its filing says it, its telemetry's lost writes and waiting parts told; null
 * for any other brief status.
 * @param {Logs} sb @param {Pick<Hears, 'told'>} recorder @param {Record<string, unknown>} brief @returns {Recovery | null}
 */
function heldAs(sb, recorder, brief) {
  if (brief['stopped'] !== true || brief['done'] === true) return null
  const given = brief['filing']
  const filing = isObject(given) ? given : {}
  // One line, as the finished answer's stop note is (realm @nick/craft, node #974).
  const stop = oneLine(stopNoteOf(brief['stop']))
  sb.log(`the run's last step could not be read; the binary's brief status says it holds the run stopped${stop ? ` (${stop})` : ''}`)
  toldFiling(recorder, filing)
  return { standing: '', why: { filed: heldFiled(filing, isObject(given)) }, ...(stop ? { stop } : {}) }
}

/**
 * A held run's stop record as the recorder notes it: filed; failed — said once, by the binary's own `the run record — `
 * line among the lost writes already told, else by HELD_UNFILED —; for any other record ("none", the binary's filing
 * attempted none), said as a record the binary attempted none of; and with no filing `reported` at all, as one the
 * binary reported no telemetry write for — each as a finished run's is.
 * @param {Record<string, unknown>} filing @param {boolean} reported @returns {Record<string, unknown>}
 */
function heldFiled(filing, reported) {
  const record = filing['record']
  if (record === 'filed') return { filed: true, lost: [] }
  if (record !== 'failed') return { filed: false, lost: [reported ? HELD_NONE : HELD_UNREPORTED] }
  const told = strings(filing['lost']).some(l => l.startsWith('the run record — '))
  return told ? { filed: false, lost: [], why: 'its loss is told' } : { filed: false, lost: [HELD_UNFILED] }
}

/**
 * The lost writes of a brief status's filing and its stopped parts' records still waiting, told.
 * @param {Pick<Hears, 'told'>} recorder @param {Record<string, unknown>} filing
 */
function toldFiling(recorder, filing) {
  const pending = Number.isInteger(filing['pending']) && Number(filing['pending']) > 0 ? Number(filing['pending']) : 0
  recorder.told([...strings(filing['lost']), ...waitingOf(pending)])
}

/** The line for `pending` stopped parts' records still waiting, none when there are none. @param {number} pending */
const waitingOf = pending => (pending ? [`the records of ${String(pending)} stopped part(s) of the run — not landed yet; a resume sends them again`] : [])

/**
 * A run the binary ended, its finished step heard; null when the step is off its form.
 * @param {Logs} sb @param {Pick<Hears, 'heard'>} recorder @param {Record<string, unknown>} step @returns {Recovery | null}
 */
function finishedAs(sb, recorder, step) {
  const read = finishedStep(step)
  if ('error' in read) return null
  sb.log(`the run's last step could not be read; the binary says it ended: ${read.step.verdict}`)
  recorder.heard(read.step)
  return { finished: read.step }
}

/**
 * A run the binary ended, read only by its brief status: its telemetry's lost writes and waiting parts told; null when
 * the brief status names no run, report or verdict.
 * @param {Logs} sb @param {Pick<Hears, 'told'>} recorder @param {Record<string, unknown>} brief @returns {Recovery | null}
 */
function unreadAs(sb, recorder, brief) {
  const ended = briefOf(brief)
  if (!ended) return null
  sb.log(`the run's last step and status could not be read whole; the binary's brief status says it ended: ${ended.verdict}`)
  recorder.told([...ended.lost, ...waitingOf(ended.pending)])
  return { unread: ended }
}
