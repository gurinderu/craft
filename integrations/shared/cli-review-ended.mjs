// How a review ended whose step its Claude Code driver lost, as the binary's recovery prints it
// (`craft review recover`, cli/bin/craft/src/recover.rs; integrations/shared/cli-step-recover.mjs), read for the
// driver's answer (integrations/shared/cli-review-steps.mjs, recovered): whether the paged ending could be read whole,
// the brief status a run is answered by when it could not, and why a run the binary finished has no record.
import { NO_OUTPUT, UNREAD_WHOLE, absolutePath, commandOutput, isObject } from './cli-review-step.mjs'
import { unreadRun } from './cli-review-paged.mjs'
import { stepText, stopNoteOf, strings } from './cli-review-step-fields.mjs'
import { hasControl } from './cli-review-keys.mjs'

/** @typedef {{ run: string, report: string, verdict: string, line: string, stopped: boolean, done: boolean, record: string, stopNote: string, degradedNotes: string[], worktree: string, prComments: Record<string, unknown> | null, sorting: Record<string, unknown> | null, lost: string[], pending: number }} Brief  a run the binary ended as its brief status says it (cli/crates/craft-review/src/status.rs, brief): record `filed`, `failed`, '' when none was attempted; stopNote, degradedNotes, worktree, prComments and sorting as a finished step's (integrations/shared/cli-review-step.mjs; sorting only its counts); lost each telemetry write after its last step that did not land; pending how many stopped parts' records still wait */

/** Whether a service step printed a JSON object. @param {unknown} got @returns {boolean} */
function printedObject(got) {
  const out = commandOutput(got)
  if ('error' in out) return false
  try {
    return isObject(JSON.parse(out.stdout))
  } catch {
    return false
  }
}

/**
 * Whether the recovery ran but left no ending that could be read — its output empty, missing or not whole (a paged
 * ending whose pages could not all be read, its page step failed or refused by the harness, included): the service
 * agent could not copy it — the finished step it embeds grows with the findings — and the recovery may be asked again
 * for the brief status (realm @nick/craft, node #522). The command's own harness refusal, the usage limit and a failed
 * command keep their own paths.
 * @param {unknown} got @returns {boolean}
 */
export function endingUnread(got) {
  const out = commandOutput(got)
  // A page step the harness refused stopped the read after the recovery ran and named its run in a first page
  // (integrations/shared/cli-review-paged.mjs); the brief recovery is another command, which that refusal does not speak for.
  if ('harness' in out) return unreadRun(got) !== null
  return 'error' in out ? out.error === NO_OUTPUT || out.error.startsWith(UNREAD_WHOLE) : !printedObject(got)
}

/**
 * The run a brief status says ended, null when it names no run, report or verdict.
 * @param {Record<string, unknown>} status @returns {Brief | null}
 */
export function briefOf(status) {
  const filing = isObject(status['filing']) ? status['filing'] : {}
  const run = absolutePath(status['run'])
  const report = absolutePath(status['report'])
  const verdict = status['verdict']
  if (run === null || report === null || typeof verdict !== 'string') return null
  const said = status['line']
  const line = typeof said === 'string' && said && !hasControl(said) ? said : verdict
  const record = typeof filing['record'] === 'string' ? filing['record'] : ''
  return { run, report, verdict, line, stopped: status['stopped'] === true, done: status['done'] === true, record, ...briefParts(status, filing) }
}

/**
 * What the brief status says beside the verdict, none of it growing with the findings: the stop, the degraded notes,
 * the worktree line, the publication's counts, and the telemetry's lost writes and waiting parts.
 * @param {Record<string, unknown>} status @param {Record<string, unknown>} filing
 */
const briefParts = (status, filing) => ({
  stopNote: stopNoteOf(status['stop']),
  degradedNotes: strings(status['degraded']),
  worktree: stepText(status['worktree']),
  prComments: isObject(status['prComments']) ? status['prComments'] : null,
  sorting: isObject(status['sorting']) ? status['sorting'] : null,
  lost: strings(filing['lost']),
  pending: Number.isInteger(filing['pending']) && Number(filing['pending']) > 0 ? Number(filing['pending']) : 0,
})

/**
 * Why a finished run has no record, naming its verdict and report ('' when the binary named none).
 * @param {{ verdict: string, report: string }} said @returns {string}
 */
export const unrecordedWhy = ({ verdict, report }) =>
  `the craft binary finished the run (${verdict || 'no verdict'}; its report is ${report || 'not named'}) but kept no finished step to file its record from, so the run store has no record of it`
