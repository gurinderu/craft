// The INCOMPLETE record of a run the craft binary never finished, for every kind's Claude Code driver (realm
// @nick/craft, nodes #551, #638): the sandbox runs no process, so a service step runs `craft <kind> unfinished` — or
// the binary's recovery of a lost step filed it already (`craft <kind> recover`, filedBy) —, and
// the binary files the record itself — from the run's directory when the run has one, keyed to the repository given
// when its start was lost or refused an argument. A binary that was never got files nothing: the answer says why. A
// step that died, threw, ran into the usage limit or answered off its form is noted as the record lost; it never fails
// the run.
import { shq } from './plugin-script.mjs'
import { seenFlags } from './cli-step-commands.mjs'
import { servicePrompt } from './cli-step-service.mjs'
import { commandOutput, isObject } from './cli-review-step.mjs'
import { RECORD_WAITS } from './review-coverage.mjs'
import { busyOf } from './cli-step-busy.mjs'

/** @typedef {import('./cli-step-service.mjs').Serve} Serve @typedef {import('./cli-review-stop.mjs').StopCause} StopCause */
/** @typedef {import('./cli-review-stop.mjs').Seen} Seen */
/**
 * What the record says: the run's directory ('' none), else the repository it is keyed to ('' the session's) and the
 * craft version, plugin root and parent engine it names; why the run is unfinished — the driver's cause, the step it
 * lost with what it saw of it (the binary chooses the cause), or the class of the argument the binary's start refused
 * —; the output tokens the driver saw spent (null none).
 * @typedef {{ run: string, repo: string, version: string, root: string, via: string, tokens: number | null } & ({ cause: StopCause } | ({ lost: 'start' | 'step' } & Seen) | { refused: string })} Unfinished
 */

/** Why no record was filed for a run whose binary was never got. */
export const NO_BINARY = 'No run record was filed: the craft binary that files it was never got.'

/** `name` with its value quoted, '' when the value is ''. @param {string} name @param {string} value */
const unfinishedFlag = (name, value) => (value ? ` ${name} ${shq(value)}` : '')

/** Why the run is unfinished, as `craft <kind> unfinished` takes it. @param {Unfinished} u @returns {string} */
function whyFlags(u) {
  if ('cause' in u) return unfinishedFlag('--cause', u.cause)
  if ('lost' in u) return `${unfinishedFlag('--lost', u.lost)}${seenFlags(u)}`
  return unfinishedFlag('--refused', u.refused)
}

/**
 * `craft <kind> unfinished` for `u`, each flag only when it says something.
 * @param {string} bin @param {string} kind @param {Unfinished} u @returns {string}
 */
export function unfinishedCommand(bin, kind, u) {
  const where = u.run
    ? unfinishedFlag('--run', u.run)
    : `${unfinishedFlag('--cwd', u.repo)}${unfinishedFlag('--craft-version', u.version)}${unfinishedFlag('--record-root', u.root)}${unfinishedFlag('--via', u.via)}`
  const why = whyFlags(u)
  const tokens = typeof u.tokens === 'number' ? ` --output-tokens ${String(Math.max(0, Math.round(u.tokens)))}` : ''
  return `${bin} ${kind} unfinished${where}${why}${tokens}`
}

/**
 * The binary's `{filed, lost, why?, pending?, unlinked?}`, or null when `stdout` is not that: `pending` the intent
 * the run's own record waits in, retained over a conflicting record, `why` where and the store's remedy, `unlinked`
 * a round link that could not be left (apart from telemetry losses).
 * @param {string} stdout @returns {{ filed: boolean, lost: string[], waitsIn: string, why: string, unlinked: string } | null}
 */
function filedOf(stdout) {
  /** @type {unknown} */
  let v
  try {
    v = JSON.parse(stdout)
  } catch {
    return null
  }
  return filedIn(v)
}

/** `v` as filedOf reads it. @param {unknown} v @returns {{ filed: boolean, lost: string[], waitsIn: string, why: string, unlinked: string } | null} */
function filedIn(v) {
  if (!isObject(v) || typeof v['filed'] !== 'boolean') return null
  /** @type {unknown} */
  const lost = v['lost']
  if (!isLosses(lost)) return null
  const why = typeof v['why'] === 'string' ? v['why'].trim() : ''
  if (!v['filed'] && !lost.length && !why) return null
  const waitsIn = typeof v['pending'] === 'string' ? v['pending'].trim() : ''
  const unlinked = typeof v['unlinked'] === 'string' ? v['unlinked'].trim() : ''
  return { filed: v['filed'], lost, waitsIn, why, unlinked }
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
 * Files `u` through the binary `bin` in a service step; each write that did not land noted by `noteLoss`, and a round
 * link that could not be left noted apart by `noteUnlinked`.
 * @param {Serve} serve @param {(what: string, why: string, landed: boolean) => void} noteLoss
 * @param {string} bin @param {string} kind @param {Unfinished} u @param {(line: string) => void} [noteUnlinked] @returns {Promise<void>}
 */
export async function fileUnfinished(serve, noteLoss, bin, kind, u, noteUnlinked) {
  const cmd = unfinishedCommand(bin, kind, u)
  /** @type {unknown} */
  let got
  try {
    got = await serve('step:unfinished', 'Record', servicePrompt(`Run exactly this one command:\n\n${cmd}`), cmd)
  } catch (e) {
    noteLoss('the run record', `its step threw: ${String(/** @type {{ message?: unknown } | null} */ (e)?.message ?? e).slice(0, 160)}`, false)
    return
  }
  // Another process held the run: nothing was filed now, and that process — or a resume once it lets go — files
  // what this stop leaves; said so, never as an answer the binary did not give.
  const busy = busyOf(got)
  if (busy) {
    noteLoss(
      'the run record',
      `not filed now: another process holds the run in ${busy.run} (${busy.why}); that process's own record, or a later resume, files what this stop leaves`,
      false,
    )
    return
  }
  const out = commandOutput(got)
  const said = 'error' in out ? null : filedOf(out.stdout)
  if (!said) {
    noteLoss('the run record', 'error' in out ? out.error : `the binary's answer was not {filed, lost}: ${JSON.stringify(out.stdout.slice(0, 120))}`, false)
    return
  }
  noteFiled(noteLoss, said, noteUnlinked)
}

/**
 * What a filing the binary did itself says (`craft <kind> recover`'s `filed`), each write that did not land noted by
 * `noteLoss` and a round link not left noted apart by `noteUnlinked`; an answer off its form is said lost.
 * @param {(what: string, why: string, landed: boolean) => void} noteLoss @param {unknown} filed
 * @param {(line: string) => void} [noteUnlinked] @returns {void}
 */
export function filedBy(noteLoss, filed, noteUnlinked) {
  const said = filedIn(filed)
  if (said) noteFiled(noteLoss, said, noteUnlinked)
  else noteLoss('the run record', `the binary's answer was not {filed, lost}: ${JSON.stringify(filed).slice(0, 120)}`, false)
}

/** @param {(what: string, why: string, landed: boolean) => void} noteLoss @param {{ lost: string[], waitsIn: string, why: string, unlinked: string }} said @param {(line: string) => void} [noteUnlinked] */
function noteFiled(noteLoss, said, noteUnlinked) {
  for (const line of said.lost) noteLoss(...lossOf(line))
  // Neither landed nor lost: said, with where it waits and how to let it land, never read as a loss.
  if (said.waitsIn) noteLoss(RECORD_WAITS, said.why, true)
  // A round link that could not be left is noted apart, never as lost telemetry.
  if (said.unlinked && noteUnlinked) noteUnlinked(said.unlinked)
}
