// The event stream of a craft binary's run (`--events json` on its stderr, cli/bin/craft/src/run/events.rs) as a host's
// tool reads it: each line an event or not, and the progress so far as one line (craft-run.mjs runs the binary).

/** @typedef {'review' | 'triage' | 'audit'} Kind  the binary's command whose `run` the host drives */
/** @typedef {{ type: string } & Record<string, unknown>} ReviewEvent */
/** @typedef {{ phase: string, round: number, running: number, done: number, failed: number, line: string }} Progress */

/** The last event of each kind's run. @type {Record<Kind, string>} */
export const RESULT = { review: 'result', triage: 'triage_result', audit: 'audit_result' }

export const START = Object.freeze(/** @type {Progress} */ ({ phase: '', round: 0, running: 0, done: 0, failed: 0, line: '' }))

/** What each event changes in the progress. @type {Record<string, (p: Progress, e: ReviewEvent) => Progress>} */
const STEPS = {
  phase: (p, e) => ({ ...p, phase: String(e['name']) }),
  round: (p, e) => ({ ...p, phase: String(e['phase']), round: Number(e['round']) }),
  task_started: p => ({ ...p, running: p.running + 1 }),
  task_finished: p => ({ ...p, running: Math.max(0, p.running - 1), done: p.done + 1 }),
  task_failed: p => ({ ...p, running: Math.max(0, p.running - 1), failed: p.failed + 1 }),
  log: (p, e) => ({ ...p, line: String(e['line']) }),
  usage_limit: (p, e) => ({ ...p, line: `usage limit: ${String(e['text'])}` }),
}

/** The progress after `event`. @param {Progress} p @param {ReviewEvent} event @returns {Progress} */
export const advance = (p, event) => STEPS[event.type]?.(p, event) ?? p

/** The progress as one line. @param {Progress} p @param {Kind} [kind] */
export function progressLine(p, kind = 'review') {
  const where = `${p.phase || 'starting'}${p.round ? `, round ${p.round}` : ''}`
  const tasks = `${p.running} running, ${p.done} done${p.failed ? `, ${p.failed} failed` : ''}`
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
