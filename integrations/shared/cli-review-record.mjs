// The telemetry of a review run as its Claude Code driver (integrations/claude-code/src/review.js,
// integrations/shared/cli-review-steps.mjs) hears it. The `craft` binary files the run itself (realm @nick/craft, nodes
// #456, #539, #551) with its own store writer (cli/crates/craft-store): a checkpoint as each of its phases ends, then the
// record when the run finishes; each submit says what its writes did, and what did not land is said in the answer. The
// driver has the binary file only the INCOMPLETE record of a run it never finished — from the run's directory, into
// its checkpoints, as `craft review run` files a run it stopped — and that of the engine's arguments the binary
// refused, apart from any run (`craft review unfinished`, integrations/shared/cli-step-unfinished.mjs; realm
// @nick/craft, node #562). A run whose binary was never got files nothing: the answer says why.
import { telemetryLossNoter, telemetryLostSection } from './review-coverage.mjs'
import { resumeHint } from './cli-review-verdict.mjs'
import { NO_BINARY, fileUnfinished, filedBy } from './cli-step-unfinished.mjs'

/** @typedef {import('./cli-step-service.mjs').Serve} Serve @typedef {import('./cli-review-stop.mjs').Why} Why */
/** @typedef {{ severity: string, file: string, line: number, title: string, ruleId: string, tier: string }} Finding  as the finished step names it */
/** @typedef {{ file: string, line: number, symbol: string, severity: string, tier: string, disposition: string, source: string, ruleId: string, title: string, why: string, toolRule?: string, sources?: unknown[], deferral?: Record<string, unknown> }} LedgerRow  as the finished step names it */
/** @typedef {(prompt: string, opts: Record<string, unknown>) => Promise<unknown>} Call */
/** @typedef {{ run: Call, route: (opts: Record<string, unknown>) => Record<string, unknown> }} Service  integrations/shared/service-agent.mjs */

/** @typedef {import('./cli-review-step.mjs').Step} Step */

/**
 * Each write the binary's telemetry after `step` could not land, kept in `lost` and logged.
 * @param {Step} step @param {string[]} lost @param {(line: string) => void} say
 */
export const heardLosses = (step, lost, say) => toldLosses(step.filing?.lost ?? [], lost, say)

/**
 * Each write `lines` says did not land, kept in `lost` and logged.
 * @param {string[]} lines @param {string[]} lost @param {(line: string) => void} say
 */
function toldLosses(lines, lost, say) {
  for (const line of lines) {
    lost.push(line)
    say(`⚠️ telemetry: ${line}`)
  }
}

/**
 * The notes a finished run's answer carries: the telemetry section, and — when the binary did not file the record —
 * how to file it again, through the driver (`driver`, as resumeHint names it; by default the Workflow).
 * @param {Step & { done: true }} finished @param {string[]} lost @param {(what: string, why: string, landed: boolean) => void} noteLoss
 * @param {string} [driver] @returns {string}
 */
export function settledNotes(finished, lost, noteLoss, driver) {
  const record = finished.filing?.record ?? ''
  if (record === 'filed') return telemetryLostSection(lost)
  // Absence is said, never left to be inferred (realm @nick/craft, node #40): a binary that wrote nothing, or
  // attempted no record, is a lost record too.
  if (record !== 'failed')
    noteLoss('the run record', finished.filing ? 'the craft binary attempted no record' : 'the craft binary reported no telemetry write', false)
  return `${telemetryLostSection(lost)}The run record can be filed again: ${resumeHint(finished.run, driver).replace(/^To resume it once agents can answer again: /, '')}`
}

/**
 * The driver's side of a run's telemetry: `at(root, bin)` names the plugin root and the binary once the run has them;
 * `heard(step)` takes what the binary's own write after that step did — its run directory and every write that did
 * not land; `named(run)` the run directory a first step's unread output named, kept only when no run is known yet (a
 * resume keeps its `run=`); `told(lines)` writes said lost where no step was read (a brief status); `settled(finished)`
 * the notes a finished run's answer carries, saying aloud a record the binary did not file; `missing(why)` those of a
 * run whose record no one can file; `file(why)` has the binary file the record of a run it never finished — or notes what its recovery filed —, and
 * `refusal(cls)` that of the engine's arguments it refused, apart from any run, so a refused resume never files into its run;
 * `notes()` what was said of the records and the telemetry section the answer carries when a write did not land. A
 * lost write never fails the run.
 * @param {{ log: (line: string) => void, budget?: { spent: () => number | null } }} sb
 * @param {{ craftVersion: string, repo: string, run?: string, via?: string, serve: Serve | null }} o  run: the run directory a resume names
 */
export function cliRecorder(sb, { craftVersion, repo, run = '', via = '', serve }) {
  /** @type {string[]} */
  const lost = []
  /** @type {string[]} */
  const said = []
  const noteLoss = telemetryLossNoter(lost, sb.log)
  /** @param {string} line */
  function noteUnlinked(line) {
    const note = `⚠️ ${line}: the branch's next round builds on an older round.`
    said.push(note)
    sb.log(note)
  }
  let craftRoot = ''
  let bin = ''
  // The run's directory: a resume's before any step is read, then the one the binary's steps name.
  let known = run
  /** @param {Step} step */
  function heard(step) {
    if (step.run) known = step.run
    heardLosses(step, lost, sb.log)
    if (step.done && step.unlinked) noteUnlinked(step.unlinked)
  }
  /** @param {Step & { done: true }} finished @returns {string} */
  const settled = finished => [...said, settledNotes(finished, lost, noteLoss)].filter(Boolean).join('\n\n')
  /** The notes of a run whose record no one can file, saying why. @param {string} why @returns {string} */
  function missing(why) {
    noteLoss('the run record', why, false)
    return telemetryLostSection(lost)
  }
  /** @param {Why | { refused: string }} why */
  async function file(why) {
    // Filed already by the binary's recovery of a lost step: what it said is noted.
    if ('filed' in why) {
      filedBy(noteLoss, why.filed, noteUnlinked)
      return
    }
    if (!bin || !serve) {
      said.push(NO_BINARY)
      return
    }
    const tokens = sb.budget?.spent() ?? null
    const runDir = 'refused' in why ? '' : known
    await fileUnfinished(serve, noteLoss, bin, 'review', { run: runDir, repo, version: craftVersion, root: craftRoot, via, tokens, ...why }, noteUnlinked)
  }
  return {
    at: (/** @type {string} */ root, /** @type {string} */ b) => {
      craftRoot = root
      bin = b
    },
    // named: the run directory a first step's unread output named, for the record when no step was read.
    named: (/** @type {string} */ r) => {
      known ||= r
    },
    heard,
    told: (/** @type {string[]} */ lines) => toldLosses(lines, lost, sb.log),
    settled,
    missing,
    file: (/** @type {Why} */ why) => file(why),
    refusal: (/** @type {string} */ cls) => file({ refused: cls }),
    notes: () => [...said, telemetryLostSection(lost)].filter(Boolean).join('\n\n'),
  }
}
