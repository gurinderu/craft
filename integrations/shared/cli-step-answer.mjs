// The parts of a step-protocol driver's answer every kind shares (integrations/shared/cli-step-driver.mjs; realm
// @nick/craft, node #453): how a stopped run is resumed, the INCOMPLETE heading, and the answer of a run the binary
// held on the usage limit. What a finished run's answer says is the kind's own.
import { RECORD_WAITS, telemetryLostSection } from './review-coverage.mjs'
import { oneLine } from './cli-review-findings.mjs'
import { indented } from './visible-text.mjs'

/** @typedef {import('./cli-step-read.mjs').KindFinished} KindFinished */

/** How a stopped run of the Workflow `engine` is resumed once agents answer again. @param {string} engine @param {string} run */
export const resumeHint = (engine, run) => `To resume it once agents can answer again: the Workflow \`craft:${engine} run=${run}\` alone.`

/** `answer`, then each note that says something. @param {string} answer @param {string[]} notes */
export const withNotes = (answer, notes) => [answer, ...notes.filter(Boolean)].join('\n\n')

/** @param {string} title @param {string} why @returns {string} */
export const incompleteAnswer = (title, why) => `## ${title}\n\n⚠️ INCOMPLETE — ${indented(why)}`

/** The notes of a finished step: each write that did not land, then what the run noted. @param {KindFinished} step @param {string[]} [more]  lost beside the step's filing @returns {string[]} */
export const finishedNotes = (step, more = []) => [telemetryLostSection([...(step.filing?.lost ?? []), ...more]).trim(), ...step.notes.map(indented)]

/** The line for a stop whose INCOMPLETE record is in the run store. */
export const IN_STORE = "The stop's INCOMPLETE record is in the run store."
/** The line for a stop whose INCOMPLETE record did not land; what was lost follows it. */
export const NOT_LANDED = "The stop's INCOMPLETE record did not land; what was lost is said below."
/** The line for a stop whose INCOMPLETE record waits in a filing intent retained over a conflict. */
export const WAITS = "The stop's INCOMPLETE record waits in a conflicting filing intent; the line below says where it waits and how to let it land."

/**
 * What the binary's filing of the stop's INCOMPLETE record did, as `craft_step::unfinished::stop_said` says it (realm
 * @nick/craft, node #946): one line, and what did not land; '' and none when the step says nothing of it.
 * @param {import('./cli-step-read.mjs').StopFiling | null} f @returns {{ line: string, lost: string[] }}
 */
export function stopSaid(f) {
  if (!f) return { line: '', lost: [] }
  if (f.pending) return { line: WAITS, lost: [...f.lost, `${RECORD_WAITS} — ${f.why}`] }
  if (f.filed) return { line: IN_STORE, lost: f.lost }
  if (!f.why && f.lost.length) return { line: NOT_LANDED, lost: f.lost }
  return { line: `No INCOMPLETE record of the stop was filed now: ${f.why}.`, lost: f.lost }
}

/**
 * The answer of a run the binary held on the usage limit: INCOMPLETE, where it is and how to resume it, and what filing
 * the stop's INCOMPLETE record did when the step says it.
 * @param {string} title @param {string} engine @param {KindFinished} step @returns {string}
 */
export function stoppedAnswer(title, engine, step) {
  const filed = stopSaid(step.stopFiling)
  return withNotes(incompleteAnswer(title, `${oneLine(step.line) || 'the run stopped'}. The run is in ${step.run}. ${resumeHint(engine, step.run)}`), [
    filed.line,
    ...finishedNotes(step, filed.lost),
  ])
}
