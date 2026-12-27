// What a host's tool says once a craft binary's run ended (craft-run.mjs runs it): the review's summary of its
// `## Verdict` block, the answer the model is told, and the word a triage's or an audit's end is titled by.
import { HELD_APART } from './cli-review-findings.mjs'
import { BUSY_EXIT } from './cli-step-busy.mjs'

/** @typedef {import('./craft-run-events.mjs').Kind} Kind */
/** @typedef {import('./craft-run.mjs').Outcome} Outcome */
/** @typedef {{ verdict: string, report: string | null, run: string | null, findings: string[] }} Summary */

/**
 * Whether the run finished with its work whole: its exit says so, or its last event where a stop that came too late to cut
 * it left it the signal's exit. @param {Outcome} o
 */
export const finishedOf = o => o.code === 0 || o.result?.['finished'] === true

/** The `- …` lines of the answer's `## Findings` section, and its sentence on the findings held apart (HELD_APART). @param {string} answer */
function findingLines(answer) {
  const lines = answer.split('\n')
  const from = lines.indexOf('## Findings')
  if (from < 0) return []
  const rest = lines.slice(from + 1)
  const end = rest.findIndex(l => l.startsWith('## '))
  return (end < 0 ? rest : rest.slice(0, end)).filter(l => l.startsWith('- ') || HELD_APART.test(l))
}

/** The verdict, the report, the run and the findings of an ended run. @param {Outcome} o @returns {Summary} */
export function summaryOf(o) {
  const text = (/** @type {string} */ k) => (typeof o.result?.[k] === 'string' && o.result[k] ? o.result[k] : null)
  // A run another process held ended on no verdict of its own: it is busy, to be tried again (exit 75).
  const verdict = o.code === BUSY_EXIT ? 'busy' : (text('verdict') ?? 'INCOMPLETE')
  return { verdict, report: text('report'), run: text('run'), findings: findingLines(o.answer) }
}

/**
 * What the host's model is told: the answer, or why there is none. The review's answer is its `## Verdict` block, which
 * says itself what did not finish; a triage or an audit that did not finish is headed INCOMPLETE, since its answer
 * (a plan file, a report) may otherwise read as finished — or BUSY when another process held its run, so nothing of it
 * was taken and the run is to be tried again (exit 75, cli/bin/craft/src/run/mod.rs, `exit_of`).
 * @param {Outcome} o @param {Kind} [kind]
 */
export function answerText(o, kind = 'review') {
  const answer = o.answer.trim()
  const said = o.said.slice(-5).join('\n')
  const none = `INCOMPLETE — the craft ${kind} gave no answer (exit ${o.code})${said ? `:\n\n${said}` : ''}`
  if (kind === 'review') return answer || `## Verdict\n\n${none}`
  if (!answer) return `⚠️ ${none}`
  if (o.code === BUSY_EXIT)
    return `⚠️ BUSY — another process holds this ${kind}'s run: \`craft ${kind} run\` exited ${BUSY_EXIT} because its step could not take the run; try again once that process lets it go.\n\n${answer}`
  return finishedOf(o) ? answer : `⚠️ INCOMPLETE — \`craft ${kind} run\` exited ${o.code}: this ${kind} did not finish.\n\n${answer}`
}

/**
 * The one word a triage's or an audit's end is titled by: `busy` when another process held its run (exit 75), `stopped`
 * when the binary stopped it, INCOMPLETE when it did not finish or named nothing finished, else the audit's verdict or
 * the triage's `plan ready`.
 * @param {Outcome} o @param {'triage' | 'audit'} kind
 */
export function endOf(o, kind) {
  const r = o.result
  if (o.code === BUSY_EXIT) return 'busy'
  if (r?.['stopped'] != null) return 'stopped'
  if (!finishedOf(o) || !r) return 'INCOMPLETE'
  const named = kind === 'audit' ? r['verdict'] : r['plan_file'] && 'plan ready'
  return typeof named === 'string' && named ? named : 'INCOMPLETE'
}
