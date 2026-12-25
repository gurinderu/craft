// The answer a review run returns (integrations/shared/cli-review-steps.mjs): a `## Verdict` heading whose first line is the
// verdict, then where the
// report is. The line is the binary's own (the finished step's `line`, the report's verdict line, which says why when
// nothing or not everything was reviewed), marked with the glyph review's verdicts open with; with `comment`, what
// landed on the PR and how many findings wait for the reviewer — the caller asked for comments, so whether they landed
// is part of the answer. Then a `## Not run` section when `notRun` names anything beyond the verdict line, the report's
// memory part verbatim, and a `## Findings` list built from the binary's JSON (integrations/shared/cli-review-findings.mjs), so a
// reader of the answer (the hosts' review summary, integrations/shared/craft-run-answer.mjs) has each finding the report
// lists — and the count of those it holds apart — without any model copying the report; and a
// run the binary held on the usage limit says `stopped: usage limit reached (<text>)`.
import { findingsList, oneLine } from './cli-review-findings.mjs'
import { indented } from './visible-text.mjs'

/** @typedef {import('./cli-review-record.mjs').Finding} Finding */
/** @typedef {{ run: string, report: string, verdict: string, line: string, degraded: boolean, degradedNotes?: string[], notRun?: string[], memorySections?: string, stopped?: boolean, stopNote?: string, worktree?: string, findings?: Finding[], unverifiedLow?: { count: number, file: string } | null, sorting?: Record<string, unknown> | null, prComments?: Record<string, unknown> | null }} Finished  stopNote: the binary's stop as a parent reads it, '' when none; worktree: the line naming craft's own worktree of the PR given the run reviewed in (realm @nick/craft, node #517) */

/**
 * The line with the glyph of its verdict, unless it opens with one already: a red verdict ⛔, a clean one ✅, any
 * other — a Warning, INCOMPLETE, PARTIAL COVERAGE — ⚠️.
 * @param {string} line @returns {string}
 */
function markedLine(line) {
  if (!/^[A-Za-z]/.test(line)) return line
  if (/^Block\b/.test(line)) return `⛔ ${line}`
  return /^Approve\b/.test(line) && !/INCOMPLETE|PARTIAL COVERAGE/.test(line) ? `✅ ${line}` : `⚠️ ${line}`
}

/** @param {string} line @param {string[]} rest @returns {string} */
const block = (line, rest) => ['## Verdict', '', markedLine(line), ...rest.flatMap(r => ['', r])].join('\n')

/** @param {unknown} v @returns {number} */
const tally = v => (typeof v === 'number' && Number.isInteger(v) && v > 0 ? v : 0)

/**
 * What came of publishing on the PR, nothing without `comment`: the comments posted — marked when not every defect is on
 * the PR —, and the doubtful findings held back.
 * @param {Ended} step @returns {string[]}
 */
function publication(step) {
  if (!step.prComments) return []
  const held = tally(step.sorting?.['doubtful'])
  return [
    postedLine(step.prComments),
    ...(held
      ? [
          `Doubtful: ${held} finding(s) held back from the PR — the report's Doubtful section lists them for the human to choose; post a chosen one only through \`craft review post\` (the craft:addressing-findings skill runs it).`,
        ]
      : []),
  ]
}

/** The posting's outcome, marked when gh failed or not every defect is on the PR. @param {Record<string, unknown>} p @returns {string} */
function postedLine(p) {
  // gh's words, one line each, as the binary's own driver says them.
  const error = typeof p['error'] === 'string' ? oneLine(p['error']) : ''
  const reason = oneLine(p['reason'])
  const short = tally(p['posted']) + tally(p['already']) < tally(p['requested'])
  const gh = error && error !== reason ? ` (gh: ${error})` : ''
  return `${error || short ? '⚠️ ' : ''}PR comments: ${tally(p['posted'])} of ${tally(p['requested'])} defect(s) posted, ${tally(p['already'])} already on the PR — ${reason}${gh}.`
}

/** @typedef {{ run: string, stopped?: boolean, stopNote?: string, worktree?: string, degraded?: boolean, degradedNotes?: string[], prComments?: Record<string, unknown> | null, sorting?: Record<string, unknown> | null }} Ended  what an ended run's answer says beside its verdict line, whether its finished step was read whole or only its brief status */

/**
 * What an ended run's answer says after its verdict line: what came of publishing on the PR, the worktree, how it ran
 * weaker than asked, its stop and how to resume it — the words its parents read (cliDegraded, limitInReport).
 * @param {Ended} step @param {string} line @param {string} [driver] @returns {string[]}
 */
const endedParts = (step, line, driver) => {
  // One line like the verdict line beside it (realm @nick/craft, node #884).
  const stop = oneLine(step.stopNote)
  return [
    ...publication(step),
    ...sentence(oneLine(step.worktree)),
    ...(step.degraded ? [degradedBlock(step.degradedNotes ?? [])] : []),
    ...(stop && !line.includes(stop) ? [`${stop}.`] : []),
    ...(step.stopped ? [resumeHint(step.run, driver)] : []),
  ]
}

/**
 * What did not run, as a `## Not run` section; '' when `step.notRun` adds nothing beyond `line` (blank rows and rows
 * `line` already carries — such as a stop's or coverage exit's own message — are dropped, since every string includes `''`).
 * @param {Finished} step @param {string} line @returns {string}
 */
function notRunSection(step, line) {
  const rows = (step.notRun ?? [])
    .map(oneLine)
    .filter(n => !line.includes(n))
    .map(n => `- ${n}`)
  return rows.length ? `## Not run\n\n${rows.join('\n')}\n\n` : ''
}

/**
 * The finished run: its verdict line and where its report is. No model copies the report: the caller reads the file.
 * @param {Finished} step @param {string} [driver]  how a stopped run is resumed with the driver (resumeHint) @returns {string}
 */
export function finishedAnswer(step, driver) {
  // One line, whatever the gate's tools or a coverage gap's paths put in it: no line of it forges one of the answer's.
  const line = oneLine(step.line || step.verdict)
  const verdict = block(line, [`The report is ${step.report} — read that file for the findings (run ${step.run}).`, ...endedParts(step, line, driver)])
  const notRun = notRunSection(step, line)
  // The report's memory part, verbatim and before the findings list, so a parent lifts what memory set aside and the
  // nested memory line as it lifts a review's (realm @nick/craft, node #196).
  const memory = (step.memorySections ?? '').trim()
  return `${verdict}\n\n${notRun}${memory ? `${memory}\n\n` : ''}${findingsList(step.findings ?? [], step.unverifiedLow ?? null)}`
}

/** `text` as the answer's one sentence, none when empty. @param {string | undefined} text @returns {string[]} */
const sentence = text => (text ? [`${text}.`] : [])

/**
 * The Degraded line, then each of the binary's notes verbatim, one bullet each: the agents of the
 * review that ran on the default type (realm @nick/craft, node #153).
 * @param {string[]} notes @returns {string}
 */
const degradedBlock = notes => [DEGRADED_LINE, ...notes.map(n => `- ${oneLine(n)}`)].join('\n')

/** The line a degraded run's answer says it by; its notes follow as bullets. */
export const DEGRADED_LINE = "⚠️ Degraded: part of this review ran weaker than asked — the report's Degraded section says how."

/**
 * How to resume the stopped run in `run`: the driver again with `run=` (`driver`, by default the Workflow), or the
 * binary's own submit, marked a resume so an answer still missing is handed out again rather than counted as a failed attempt.
 * @param {string} run @param {string} [driver] @returns {string}
 */
export const resumeHint = (run, driver = `the Workflow \`craft:review run=${run}\``) =>
  `To resume it once agents can answer again: ${driver}, or the binary \`craft review submit --run '${run.replace(/'/g, "'\\''")}' --resume\`.`

/** The opening of the findings list of an answer whose findings were not read back, which a parent reads it by. */
export const UNREAD_FINDINGS = 'Not read back'

/**
 * A run the binary ended whose finished step could not be read back, only its brief status (realm @nick/craft, node
 * #522): its verdict line and report, said aloud that no findings list and no memory part came with it — the report
 * has them —, and what its brief status carries beside them as a finished answer says it.
 * @param {import('./cli-review-ended.mjs').Brief} b @returns {string}
 */
export function unreadAnswer(b) {
  const verdict = block(oneLine(b.line), [
    `The report is ${b.report} — read that file for the findings (run ${b.run}).`,
    "⚠️ The run's finished step could not be read back whole (too large for the service agent to copy), so this answer lists no findings and no memory part: the report has them.",
    ...endedParts({ ...b, degraded: b.degradedNotes.length > 0 }, oneLine(b.line)),
  ])
  return `${verdict}\n\n## Findings\n\n${UNREAD_FINDINGS} — the report ${b.report} lists them.`
}

/** A run that did not finish: INCOMPLETE, and why. @param {string} why @returns {string} */
export const stoppedAnswer = why => block(`INCOMPLETE — ${indented(why)}`, [])
