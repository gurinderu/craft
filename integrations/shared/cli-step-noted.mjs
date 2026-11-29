// A round's degraded notes kept in its run as they arise (realm @nick/craft, nodes #752, #762), for every kind's Claude
// Code driver: the sandbox writes no file and the Workflow can be cut between a round's tasks and its submit, so a
// service step runs `craft <kind> note`, which keeps them in `<run>/host-degraded.json` — the file the native host
// driver keeps a round's notes in — for the next submit, a resume's too, to take. The submit still names every note
// itself (`--degraded`), so a note step that died loses nothing a submit carries.
import { taskRunner } from './cli-review-task.mjs'
import { stepCommands } from './cli-step-commands.mjs'
import { servicePrompt } from './cli-step-service.mjs'
import { isObject } from './cli-review-step.mjs'

/** @typedef {import('./cli-review-steps.mjs').Sandbox} Sandbox @typedef {import('./cli-step-service.mjs').Serve} Serve */
/** @typedef {(notes: string[], replaces: string[]) => Promise<boolean>} Keep  keeps `notes` in the run in place of `replaces`; whether it landed */

/** @param {string[]} a @param {string[]} b */
const same = (a, b) => a.length === b.length && a.every((n, i) => n === b[i])

/**
 * The writer of one round's notes at a time: each note step waits for the one before, and the notes asked for while
 * one runs go in one step after it, the latest only. A note said again (its count grown) replaces the one the run
 * holds. `drained()` settles once no step runs, a throw (a spent budget) its to raise; `submitted()` says a submit
 * took what the run held.
 * @param {Keep} keep
 */
export function noteKeeper(keep) {
  /** @type {string[]} the round's notes the run holds, as far as a landed step says */
  let held = []
  /** @type {string[] | null} */
  let wanted = null
  /** @type {Promise<void>} */
  let flight = Promise.resolve()
  let busy = false
  async function pump() {
    try {
      while (wanted && !same(wanted, held)) {
        const now = wanted
        wanted = null
        if (
          await keep(
            now,
            held.filter(n => !now.includes(n)),
          )
        )
          held = now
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
      // Raised by `drained`, which the submit awaits; never left unhandled meanwhile.
      flight.catch(() => {})
    },
    drained: () => flight,
    submitted() {
      held = []
    },
  }
}

/**
 * The note step of the run `run` of the kind `kind`: `craft <kind> note` run by a service step, a step that did not
 * exit 0 logged — its notes still go with the submit.
 * @param {Serve} serve @param {(message: string) => void} say @param {string} kind @param {string} bin @param {string} run
 * @returns {Keep}
 */
export const noteStep = (serve, say, kind, bin, run) => async (notes, replaces) => {
  const cmd = stepCommands(kind).note(bin, run, notes, replaces)
  const got = await serve('step:note', 'Agents', servicePrompt(`Run exactly this one command:\n\n${cmd}`), cmd)
  if (isObject(got) && got['exitCode'] === 0) return true
  const why = isObject(got)
    ? String(got['stderr'] ?? '')
        .trim()
        .slice(0, 200) || `exit ${String(got['exitCode'])}`
    : 'its agent died'
  say(`⚠️ the round's degraded notes could not be kept in the run (${why}); the submit still carries them, but a Workflow cut before it loses them`)
  return false
}

/**
 * The task runner of one run (integrations/shared/cli-review-task.mjs) whose degraded notes are kept in the run as
 * they arise, through `keep`: `begin(round)` as the round's tasks go out, `degraded(round)` once every note step is
 * done, `submitted()` once a submit read back a step.
 * @param {Sandbox} sb @param {() => boolean} stopped @param {Keep} keep
 */
export function keptTasks(sb, stopped, keep) {
  let round = 0
  const keeper = noteKeeper(keep)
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
      await keeper.drained()
      return tasks.degraded(r)
    },
    submitted: () => keeper.submitted(),
  }
}
