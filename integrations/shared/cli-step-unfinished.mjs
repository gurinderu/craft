// The INCOMPLETE record of a run the craft binary never finished, for every kind's Claude Code driver (realm
// @nick/craft, nodes #551, #638): the sandbox runs no process, so a service step runs `craft <kind> unfinished`, and
// the binary files the record itself — from the run's directory when the run has one, keyed to the repository given
// when its start was lost or refused an argument. A binary that was never got files nothing: the answer says why. A
// step that died, threw, ran into the usage limit or answered off its form is noted as the record lost; it never fails
// the run.
import { shq } from './plugin-script.mjs'
import { servicePrompt } from './cli-step-service.mjs'
import { commandOutput, isObject } from './cli-review-step.mjs'
import { RECORD_WAITS } from './review-coverage.mjs'

/** @typedef {import('./cli-step-service.mjs').Serve} Serve @typedef {import('./cli-review-stop.mjs').StopCause} StopCause */
/**
 * What the record says: the run's directory ('' none), else the repository it is keyed to ('' the session's) and the
 * craft version, plugin root and parent engine it names; why the run is unfinished — the driver's cause, or the class of
 * the argument the binary's start refused —; the output tokens the driver saw spent (null none).
 * @typedef {{ run: string, repo: string, version: string, root: string, via: string, tokens: number | null } & ({ cause: StopCause } | { refused: string })} Unfinished
 */

/** Why no record was filed for a run whose binary was never got. */
export const NO_BINARY = 'No run record was filed: the craft binary that files it was never got.'
/** Why no record was filed for an argument the driver refused before it got the binary. */
export const REFUSED_FIRST = 'No run record was filed: the argument was refused before the craft binary was got.'

/** `name` with its value quoted, '' when the value is ''. @param {string} name @param {string} value */
const unfinishedFlag = (name, value) => (value ? ` ${name} ${shq(value)}` : '')

/**
 * `craft <kind> unfinished` for `u`, each flag only when it says something.
 * @param {string} bin @param {string} kind @param {Unfinished} u @returns {string}
 */
export function unfinishedCommand(bin, kind, u) {
  const where = u.run
    ? unfinishedFlag('--run', u.run)
    : `${unfinishedFlag('--cwd', u.repo)}${unfinishedFlag('--craft-version', u.version)}${unfinishedFlag('--record-root', u.root)}${unfinishedFlag('--via', u.via)}`
  const why = 'cause' in u ? unfinishedFlag('--cause', u.cause) : unfinishedFlag('--refused', u.refused)
  const tokens = typeof u.tokens === 'number' ? ` --output-tokens ${String(Math.max(0, Math.round(u.tokens)))}` : ''
  return `${bin} ${kind} unfinished${where}${why}${tokens}`
}

/**
 * The binary's `{filed, lost, why?, pending?}`, or null when `stdout` is not that: `pending` the intent the run's own
 * record waits in, retained over a conflicting record, `why` where and the store's remedy.
 * @param {string} stdout @returns {{ filed: boolean, lost: string[], waitsIn: string, why: string } | null}
 */
function filedOf(stdout) {
  /** @type {unknown} */
  let v
  try {
    v = JSON.parse(stdout)
  } catch {
    return null
  }
  if (!isObject(v) || typeof v['filed'] !== 'boolean') return null
  /** @type {unknown} */
  const lost = v['lost']
  if (!isLosses(lost)) return null
  const why = typeof v['why'] === 'string' ? v['why'].trim() : ''
  if (!v['filed'] && !lost.length && !why) return null
  const waitsIn = typeof v['pending'] === 'string' ? v['pending'].trim() : ''
  return { filed: v['filed'], lost, waitsIn, why }
}

/** @param {unknown} value @returns {value is string[]} */
function isLosses(value) {
  return Array.isArray(value) && value.every(l => typeof l === 'string' && l.trim())
}

/** A lost line `<what> — <why>` as the loss noter takes it. @param {string} line @returns {[string, string, boolean]} */
function lossOf(line) {
  const at = line.indexOf(' — ')
  const what = at < 0 ? 'the run record' : line.slice(0, at)
  const why = at < 0 ? line : line.slice(at + 3)
  return [what, why, what.startsWith('the run directory (the record itself landed)')]
}

/**
 * Files `u` through the binary `bin` in a service step; each write that did not land noted by `noteLoss`.
 * @param {Serve} serve @param {(what: string, why: string, landed: boolean) => void} noteLoss
 * @param {string} bin @param {string} kind @param {Unfinished} u @returns {Promise<void>}
 */
export async function fileUnfinished(serve, noteLoss, bin, kind, u) {
  const cmd = unfinishedCommand(bin, kind, u)
  /** @type {unknown} */
  let got
  try {
    got = await serve('step:unfinished', 'Record', servicePrompt(`Run exactly this one command:\n\n${cmd}`), cmd)
  } catch (e) {
    noteLoss('the run record', `its step threw: ${String(/** @type {{ message?: unknown } | null} */ (e)?.message ?? e).slice(0, 160)}`, false)
    return
  }
  const out = commandOutput(got)
  const said = 'error' in out ? null : filedOf(out.stdout)
  if (!said) {
    noteLoss('the run record', 'error' in out ? out.error : `the binary's answer was not {filed, lost}: ${JSON.stringify(out.stdout.slice(0, 120))}`, false)
    return
  }
  for (const line of said.lost) noteLoss(...lossOf(line))
  // Neither landed nor lost: said, with where it waits and how to let it land, never read as a loss.
  if (said.waitsIn) noteLoss(RECORD_WAITS, said.why, true)
}
