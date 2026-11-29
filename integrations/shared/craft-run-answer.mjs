// What a host's tool says once a craft binary's run ended (craft-run.mjs runs it): the review's summary of its
// `## Verdict` block, the answer the model is told, and the word a triage's or an audit's end is titled by.
import { HELD_APART } from './cli-review-findings.mjs'

/** @typedef {import('./craft-run-events.mjs').Kind} Kind */
/** @typedef {import('./craft-run.mjs').Outcome} Outcome */
/** @typedef {{ verdict: string, report: string | null, run: string | null, findings: string[] }} Summary */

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
  return { verdict: text('verdict') ?? 'INCOMPLETE', report: text('report'), run: text('run'), findings: findingLines(o.answer) }
}

/**
 * What the host's model is told: the answer, or why there is none. The review's answer is its `## Verdict` block, which
 * says itself what did not finish; a triage or an audit that exited non-zero is headed INCOMPLETE, since its answer
 * (a plan file, a report) may otherwise read as finished.
 * @param {Outcome} o @param {Kind} [kind]
 */
export function answerText(o, kind = 'review') {
  const answer = o.answer.trim()
  const said = o.said.slice(-5).join('\n')
  const none = `INCOMPLETE — the craft ${kind} gave no answer (exit ${o.code})${said ? `:\n\n${said}` : ''}`
  if (kind === 'review') return answer || `## Verdict\n\n${none}`
  if (!answer) return `⚠️ ${none}`
  return o.code === 0 ? answer : `⚠️ INCOMPLETE — \`craft ${kind} run\` exited ${o.code}: this ${kind} did not finish.\n\n${answer}`
}

/**
 * The one word a triage's or an audit's end is titled by: `stopped` when the binary stopped it, INCOMPLETE when it
 * exited non-zero or named nothing finished, else the audit's verdict or the triage's `plan ready`.
 * @param {Outcome} o @param {'triage' | 'audit'} kind
 */
export function endOf(o, kind) {
  const r = o.result
  if (r?.['stopped'] != null) return 'stopped'
  if (o.code !== 0 || !r) return 'INCOMPLETE'
  const named = kind === 'audit' ? r['verdict'] : r['plan_file'] && 'plan ready'
  return typeof named === 'string' && named ? named : 'INCOMPLETE'
}
