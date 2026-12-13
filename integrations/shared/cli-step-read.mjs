// The step `craft <kind> start | submit | status` prints, as a driver of the CLI's step protocol reads it (realm
// @nick/craft, node #453), for any kind that ends in files the launching session reads — the triage's plan, the audit's
// report: a pending step's tasks, the same every kind hands out; a finished step's fields, which are the kind's
// (`StepKind.finished`); and a run stopped on the usage limit read as the finished step that says so.
import { absolutePath, commandOutput, filingOf, isObject, pendingTasks } from './cli-review-step.mjs'
import { stepText, stopNoteOf, strings } from './cli-review-step-fields.mjs'

/** @typedef {import('./cli-review-step.mjs').Task} Task @typedef {import('./cli-review-step.mjs').Filing} Filing */
/** @typedef {{ run: string, done: false, tasks: Task[], phase: string, repo: string }} KindPending  repo: the repository the binary audits or triages, '' when it names none */
/** @typedef {{ filed: boolean, lost: string[], why: string, pending: string }} StopFiling  what the binary's filing of the stop it holds the run at did (`stopFiling`) */
/** @typedef {{ run: string, done: true, stopped: boolean, line: string, notes: string[], filing: Filing | null, stopFiling: StopFiling | null }} KindFinished  stopped: the binary held the run on the usage limit, `line` says why; stopFiling: what filing that stop's INCOMPLETE record did, null when the step says nothing of it */
/** @typedef {{ error: string, harness?: string, busy?: import('./cli-step-busy.mjs').Busy }} Unread  busy: another process held the run, nothing taken (integrations/shared/cli-step-busy.mjs) */

/**
 * One kind of run the shared driver (integrations/shared/cli-step-driver.mjs) drives: the Workflow it is, the binary's
 * command, its answer's heading, how it starts — the binary judging the engine's arguments it is handed
 * (integrations/shared/cli-step-args.mjs) —, and what its finished step holds and says.
 * @template {KindFinished} F
 * @typedef {object} StepKind
 * @property {string} engine  the Workflow's name, the record's, and the one a resume is launched by
 * @property {string} kind  the binary's command: `craft <kind> start | submit | status`
 * @property {string} title  the heading of the answer
 * @property {number} maxRounds  the rounds after which the driver gives up, a backstop: the binary decides when the run is done
 * @property {(bin: string, version: string, recordRoot: string, root: string) => string} start  the start's command line, the
 *   engine's arguments aside: the run filed through `recordRoot`, its prompts naming the skills under `root` ('' when the
 *   binary looks above itself)
 * @property {string} startTimeout  how the service agent runs the start
 * @property {(v: Record<string, unknown>) => { step: F } | { error: string }} finished  a finished step's fields, or why it cannot be read
 * @property {(step: F) => string} answer  the answer of a run the binary ended
 */

/** An absolute path an agent can quote, else ''. @param {unknown} v @returns {string} */
export const pathOf = v => absolutePath(v) ?? ''

/**
 * The fields every kind's finished step carries: its run, whether the binary held it on the usage limit and the line
 * saying so, how to resume it, the record file, what the host said and the run noted, and what filing the record did.
 * @param {Record<string, unknown>} v
 * @returns {KindFinished & { recordFile: string, resume: string, degraded: string[] }}
 */
export const finishedFields = v => ({
  run: String(v['run']),
  done: true,
  stopped: isObject(v['stopped']),
  recordFile: pathOf(v['recordFile']),
  line: stepText(v['line']),
  resume: stepText(v['resume']),
  degraded: strings(v['degraded']),
  notes: strings(v['notes']),
  filing: filingOf(v['filing']),
  stopFiling: stopFilingOf(v['stopFiling']),
})

/** What the binary's filing of a stop did, null when it says nothing. @param {unknown} v @returns {StopFiling | null} */
const stopFilingOf = v =>
  isObject(v) ? { filed: v['filed'] === true, lost: strings(v['lost']), why: stepText(v['why']), pending: stepText(v['pending']) } : null

/**
 * The JSON object a command printed, or why there is none. @param {unknown} got @param {string} what  what printed it
 * @returns {{ v: Record<string, unknown> } | Unread}
 */
function printed(got, what) {
  const out = commandOutput(got)
  if ('error' in out) return out
  try {
    /** @type {unknown} */
    const v = JSON.parse(out.stdout)
    return isObject(v) ? { v } : { error: `the ${what} is no JSON object` }
  } catch {
    return { error: `the ${what} printed no JSON: ${out.stdout.slice(0, 200)}` }
  }
}

/**
 * The step the binary printed, or why it cannot be read: no JSON, no run directory, a pending step with no well-formed
 * task, or a finished one its kind cannot read.
 * @template {KindFinished} F
 * @param {unknown} got @param {(v: Record<string, unknown>) => { step: F } | { error: string }} finished
 * @returns {{ step: KindPending | F } | Unread}
 */
export function readStepWith(got, finished) {
  const read = printed(got, 'command')
  if ('error' in read) return read
  const { v } = read
  if (!pathOf(v['run'])) return { error: 'the step names no run directory' }
  return v['done'] === true ? finished(v) : pending(v)
}

/** @param {Record<string, unknown>} v @returns {{ step: KindPending } | { error: string }} */
function pending(v) {
  const read = pendingTasks(v)
  if ('error' in read) return read
  return { step: { run: String(v['run']), done: false, tasks: read.tasks, phase: stepText(v['phase']), repo: stepText(v['repo']) } }
}

/**
 * The step a run ended with, as the binary's recovery printed it (integrations/shared/cli-step-recover.mjs): its
 * finished step — or, for a run the binary holds stopped on the usage limit, its status read as the finished step it
 * would be, the stop's note as its line.
 * @template {KindFinished} F
 * @param {Record<string, unknown>} v @param {(v: Record<string, unknown>) => { step: F } | { error: string }} finished
 * @returns {{ step: F } | { error: string }}
 */
export function statusStep(v, finished) {
  const stopped = isObject(v['stopped']) && v['done'] !== true
  return finished(stopped ? { ...v, run: String(v['run'] ?? ''), done: true, line: stopNoteOf(v['stopped']), resume: '' } : v)
}
