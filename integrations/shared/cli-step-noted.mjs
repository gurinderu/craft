// A round's degraded notes kept in its run as they arise (realm @nick/craft, nodes #752, #762), for every kind's Claude
// Code driver: the sandbox writes no file and the Workflow can be cut between a round's tasks and its submit, so a
// service step runs `craft <kind> note`, which keeps them in `<run>/host-degraded.json` — the file the native host
// driver keeps a round's notes in — for the next submit, a resume's too, to take. The submit still names every note
// itself (`--degraded`), so a note step that died, threw or never answered loses nothing a submit carries: a note step
// is best effort and never holds the round's submit.
import { taskRunner } from './cli-review-task.mjs'
import { stepCommands } from './cli-step-commands.mjs'
import { servicePrompt } from './cli-step-service.mjs'
import { isObject } from './cli-review-step.mjs'
import { makeDeadlineBudget } from './agent-deadline.mjs'

/** @typedef {import('./cli-review-steps.mjs').Sandbox} Sandbox @typedef {import('./cli-step-service.mjs').Serve} Serve */
/**
 * @typedef {(notes: string[], replaces: string[]) => Promise<string[] | null>} Keep  keeps `notes` in the run in place
 *   of `replaces`: those of `notes` the run then holds, as the binary says it, or null when the step did not land
 */

// How long a round's submit waits for its note steps: one service step running one short command. Past it the submit
// goes on, carrying the notes itself.
export const NOTE_WAIT_MS = 120000

/** @param {string[]} a @param {string[]} b */
const same = (a, b) => a.length === b.length && a.every((n, i) => n === b[i])

/**
 * The writer of one round's notes at a time: each note step waits for the one before, and the notes asked for while
 * one runs go in one step after it, the latest only. A note said again (its count grown) replaces the one the run
 * holds, as the last landed step said it. None is asked for once `stopped()`: the run dispatches no more work.
 * `drained()` settles once no step runs; `submitted()` says a submit took what the run held.
 * @param {Keep} keep @param {() => boolean} [stopped]
 */
export function noteKeeper(keep, stopped = () => false) {
  /** @type {string[]} the round's notes the run holds, as the last landed step said */
  let held = []
  /** @type {string[] | null} */
  let wanted = null
  /** @type {Promise<void>} */
  let flight = Promise.resolve()
  let busy = false
  async function pump() {
    try {
      while (wanted && !same(wanted, held) && !stopped()) {
        const now = wanted
        wanted = null
        const kept = await keep(
          now,
          held.filter(n => !now.includes(n)),
        )
        if (kept) held = kept
      }
    } finally {
      wanted = null
      busy = false
    }
  }
  return {
    /** @param {string[]} notes  the round's notes as they stand now */
    want(notes) {
      wanted = notes
      if (busy) return
      busy = true
      flight = pump()
      // A keep never throws (noteStep catches); a stray rejection is never left unhandled.
      flight.catch(() => {})
    },
    drained: () => flight,
    submitted() {
      held = []
    },
  }
}

/** What a note step's `kept` says, or null when its stdout is not `{run, kept: string[]}`. @param {unknown} stdout @returns {string[] | null} */
function keptOf(stdout) {
  /** @type {unknown} */
  let v
  try {
    v = JSON.parse(String(stdout))
  } catch {
    return null
  }
  const kept = isObject(v) ? v['kept'] : null
  return Array.isArray(kept) && kept.every(n => typeof n === 'string') ? kept : null
}

/** A throw's first words. @param {unknown} e */
const threwText = e => String(/** @type {{ message?: unknown } | null} */ (e)?.message ?? e).slice(0, 160)

/**
 * Why a note step that ran did not land: its exit and stderr, or the stdout that was not the binary's answer.
 * @param {Record<string, unknown>} got @returns {string}
 */
function unlanded(got) {
  if (got['exitCode'] === 0) return `its answer was not the binary's {run, kept}: ${JSON.stringify(String(got['stdout'] ?? '').slice(0, 120))}`
  const stderr = String(got['stderr'] ?? '')
    .trim()
    .slice(0, 200)
  return stderr || `exit ${String(got['exitCode'])}`
}

/**
 * The note step of the run `run` of the kind `kind`: `craft <kind> note` run by a service step; the notes of `notes`
 * the binary says the run holds, or null — a step that died, threw, ran into the usage limit, failed or answered off
 * its schema said in the log, its notes still going with the submit. A throw is never raised: the sandbox's words for
 * a spent budget are not known to tell it apart, and the submit's own step meets the same budget and raises it.
 * @param {Serve} serve @param {(message: string) => void} say @param {string} kind @param {string} bin @param {string} run
 * @returns {Keep}
 */
export const noteStep = (serve, say, kind, bin, run) => async (notes, replaces) => {
  const cmd = stepCommands(kind).note(bin, run, notes, replaces)
  const lost = (/** @type {string} */ why) =>
    say(`⚠️ the round's degraded notes could not be kept in the run (${why}); the submit still carries them, but a Workflow cut before it loses them`)
  /** @type {unknown} */
  let got
  try {
    got = await serve('step:note', 'Agents', servicePrompt(`Run exactly this one command:\n\n${cmd}`), cmd)
  } catch (e) {
    lost(`its agent threw: ${threwText(e)}`)
    return null
  }
  if (!isObject(got)) {
    lost('its agent died')
    return null
  }
  if (typeof got['limit'] === 'string') {
    say(
      `⛔ usage limit reached (${got['limit']}) before the round's degraded notes were kept in the run; the submit still carries them, but a Workflow cut before it loses them`,
    )
    return null
  }
  const kept = got['exitCode'] === 0 ? keptOf(got['stdout']) : null
  if (kept) return notes.filter(n => kept.includes(n.trim()))
  lost(unlanded(got))
  return null
}

/**
 * The task runner of one run (integrations/shared/cli-review-task.mjs) whose degraded notes are kept in the run as
 * they arise, through `keep`, none once `stopped()`: `begin(round)` as the round's tasks go out, `degraded(round)` once
 * every note step is done or `waitMs` has passed, `submitted()` once a submit read back a step.
 * @param {Sandbox} sb @param {() => boolean} stopped @param {Keep} keep @param {{ waitMs?: number }} [opts]
 */
export function keptTasks(sb, stopped, keep, { waitMs = NOTE_WAIT_MS } = {}) {
  let round = 0
  const keeper = noteKeeper(keep, stopped)
  const tasks = taskRunner(sb, stopped, () => keeper.want(tasks.peek(round)))
  return {
    run: tasks.run,
    abandoned: tasks.abandoned,
    /** @param {number} r */
    begin: r => {
      round = r
    },
    /** @param {number} r @returns {Promise<string[]>} */
    degraded: async r => {
      const wait = makeDeadlineBudget(waitMs)
      try {
        const late = await Promise.race([keeper.drained().then(() => false), wait.hit.then(() => true)])
        if (late)
          sb.log(
            `⚠️ round ${String(r)}: a degraded note step had not answered in ${String(Math.round(waitMs / 1000))}s — the submit goes on and carries the notes itself`,
          )
      } finally {
        wait.dispose()
      }
      return tasks.degraded(r)
    },
    submitted: () => keeper.submitted(),
  }
}
