// The event stream of a craft binary's run (`--events json` on its stderr, cli/bin/craft/src/run/events.rs) as a host's
// tool reads it: each line an event or not, and the progress so far as one line (craft-run.mjs runs the binary).

/** @typedef {'review' | 'triage' | 'audit'} Kind  the binary's command whose `run` the host drives */
/** @typedef {{ type: string } & Record<string, unknown>} ReviewEvent */
/** @typedef {{ phase: string, round: number, running: number, done: number, failed: number, retried: number, line: string, run?: string }} Progress  run: the run directory, once the binary named it */

/** The last event of each kind's run. @type {Record<Kind, string>} */
export const RESULT = { review: 'result', triage: 'triage_result', audit: 'audit_result' }

export const START = Object.freeze(/** @type {Progress} */ ({ phase: '', round: 0, running: 0, done: 0, failed: 0, retried: 0, line: '' }))

// How the binary's pace says a run the provider refused for its request rate is asked again, as a `task_failed` reason
// (cli/crates/craft-agent/src/runner.rs): the task starts again, so it is retried, not failed.
export const ASKED_AGAIN = 'refused for its request rate, asked again'

// The phase the binary names while a review's submit waits on the change's mutants, its next log line saying for how long
// (cli/bin/craft/src/run/drive.rs, realm @nick/craft, node #948): no task runs then, so the line is the progress.
export const WAITING_PHASE = 'mutants'

/** A task's process that gave no reply: retried when the pace asks it again, else failed. @param {Progress} p @param {ReviewEvent} e @returns {Progress} */
function taskFailed(p, e) {
  const running = Math.max(0, p.running - 1)
  return String(e['reason']).startsWith(ASKED_AGAIN) ? { ...p, running, retried: p.retried + 1 } : { ...p, running, failed: p.failed + 1 }
}

/** What each event changes in the progress. @type {Record<string, (p: Progress, e: ReviewEvent) => Progress>} */
const STEPS = {
  phase: (p, e) => ({ ...p, phase: String(e['name']), line: '' }),
  run_identified: (p, e) => ({ ...p, run: String(e['run']) }),
  round: (p, e) => ({ ...p, phase: String(e['phase']), round: Number(e['round']) }),
  task_started: p => ({ ...p, running: p.running + 1 }),
  task_finished: p => ({ ...p, running: Math.max(0, p.running - 1), done: p.done + 1 }),
  task_failed: taskFailed,
  log: (p, e) => ({ ...p, line: String(e['line']) }),
  usage_limit: (p, e) => ({ ...p, line: `usage limit: ${String(e['text'])}` }),
}

/** The progress after `event`. @param {Progress} p @param {ReviewEvent} event @returns {Progress} */
export const advance = (p, event) => STEPS[event.type]?.(p, event) ?? p

// The phases the binary names while it may still refuse what it was asked (cli/bin/craft/src/run/drive.rs).
const OPENING = ['', 'start', 'resume']

/** Whether the run has begun: the binary named its directory, or went past the phases it can refuse the call in. @param {Progress} p */
export const begun = p => p.run !== undefined || !OPENING.includes(p.phase)

/** The progress as one line. @param {Progress} p @param {Kind} [kind] */
export function progressLine(p, kind = 'review') {
  const where = `${p.phase || 'starting'}${p.round ? `, round ${p.round}` : ''}`
  if (p.phase === WAITING_PHASE && p.line) return `craft ${kind}: ${where} — ${p.line}`
  const tasks = `${p.running} running, ${p.done} done${p.failed ? `, ${p.failed} failed` : ''}${p.retried ? `, ${p.retried} retried` : ''}`
  return `craft ${kind}: ${where} — ${tasks}`
}

/** The event a stderr line is, or null for any other line. @param {string} line @returns {ReviewEvent | null} */
export function eventOf(line) {
  if (!line.startsWith('{')) return null
  try {
    /** @type {unknown} */
    const value = JSON.parse(line)
    return value && typeof value === 'object' && 'type' in value && typeof value.type === 'string' ? /** @type {ReviewEvent} */ (value) : null
  } catch {
    return null
  }
}
