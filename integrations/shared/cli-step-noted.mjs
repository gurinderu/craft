// What a round's tasks were seen to do, kept in its run as it arises (realm @nick/craft, nodes #752, #762, #841), for
// every kind's Claude Code driver: the sandbox writes no file and the Workflow can be cut between a round's tasks and
// its submit, so when a task goes to the default agent in place of the one its plan named and the plan says the run is
// weaker for it, a service step runs `craft <kind> note` with the round's observations so far; the binary keeps them
// and the notes they give for the next submit, a resume's too. The submit still carries every observation itself, so
// a note step that died, threw or never answered loses nothing a submit carries: a note step is best effort and never
// holds the round's submit.
import { taskRunner } from './cli-review-task.mjs'
import { stepCommands } from './cli-step-commands.mjs'
import { servicePrompt } from './cli-step-service.mjs'
import { isObject } from './cli-review-step.mjs'
import { makeDeadlineBudget } from './agent-deadline.mjs'

/** @typedef {import('./cli-review-steps.mjs').Sandbox} Sandbox @typedef {import('./cli-step-service.mjs').Serve} Serve */
/** @typedef {import('./cli-review-task.mjs').Observation} Observation */
/** @typedef {(observed: string) => Promise<boolean>} Keep  keeps the round's observations in the run: whether the step landed */

// How long a round's submit waits for its note steps: one service step running one short command. Past it the submit
// goes on, carrying the observations itself.
export const NOTE_WAIT_MS = 120000

/**
 * The round's observations as `--observed` carries them, '' when none is worth saying: the tasks of which a run
 * outlived its deadline, or ran on the default agent in place of another, with their runs — what the binary reads. A
 * task that answered, or failed with nothing in its place, says nothing it reads; of the failures that sent an agent's
 * tasks to the default agent, the binary reads only the first and last one's words and whether one says the agent's
 * type is missing (cli/crates/craft-step/src/claude/derive.rs), so only those go. Leaving the rest out keeps the
 * command the service agent copies short: two hundred fallen lens tasks of one agent stay under 20 KiB.
 * @param {number} round @param {Observation[]} seen @returns {string}
 */
export function observedArg(round, seen) {
  const telling = (/** @type {Observation} */ o) => o.got === 'deadline' || (o.on === 'default' && o.agent !== undefined)
  const kept = readFailures(seen)
  const said = seen.filter((o, i) => seen.some(x => x.id === o.id && telling(x)) && (!failedOver(seen, o) || kept.has(i)))
  return said.length ? JSON.stringify({ round, tasks: said }) : ''
}

/** Whether `o` is a failure of a plan's agent that sent its task to the default agent. @param {Observation[]} seen @param {Observation} o */
const failedOver = (seen, o) =>
  o.on === 'named' && o.agent !== undefined && (o.got === 'threw' || o.got === 'empty') && seen.some(x => x.id === o.id && x.on === 'default')

/**
 * Whether a throw says the agent's type is not registered, as the binary reads it (`words::is_missing`, realm
 * @nick/craft, node #152). @param {Observation} o
 */
const saysTypeMissing = o => {
  const said = o.said ?? ''
  const m = said.toLowerCase()
  return o.got === 'threw' && m.includes('not found') && (m.includes('agent type') || said.includes(String(o.agent)))
}

/** The failures the binary reads, by their place in `seen`: each agent's first, last and first missing type. @param {Observation[]} seen */
function readFailures(seen) {
  /** @type {Map<string, { first: number, last: number, missing: number }>} */
  const by = new Map()
  seen.forEach((o, i) => {
    if (!failedOver(seen, o)) return
    const at = by.get(String(o.agent)) ?? { first: i, last: i, missing: -1 }
    at.last = i
    if (at.missing < 0 && saysTypeMissing(o)) at.missing = i
    by.set(String(o.agent), at)
  })
  return new Set([...by.values()].flatMap(a => [a.first, a.last, a.missing]))
}

/**
 * The writer of one round's observations at a time: each note step waits for the one before, and the observations
 * asked for while one runs go in one step after it, the latest only; what the run holds already is not sent again.
 * None is asked for once `stopped()`: the run dispatches no more work. `drained()` settles once no step runs;
 * `submitted()` says a submit took what the run held.
 * @param {Keep} keep @param {() => boolean} [stopped]
 */
export function noteKeeper(keep, stopped = () => false) {
  /** the observations the run holds, as the last landed step sent them */
  let held = ''
  /** @type {string | null} */
  let wanted = null
  /** @type {Promise<void>} */
  let flight = Promise.resolve()
  let busy = false
  async function pump() {
    try {
      while (wanted && wanted !== held && !stopped()) {
        const now = wanted
        wanted = null
        if (await keep(now)) held = now
      }
    } finally {
      wanted = null
      busy = false
    }
  }
  return {
    /** @param {string} observed  the round's observations as they stand now */
    want(observed) {
      wanted = observed
      if (busy) return
      busy = true
      flight = pump()
      // A keep never throws (noteStep catches); a stray rejection is never left unhandled.
      flight.catch(() => {})
    },
    drained: () => flight,
    submitted() {
      held = ''
    },
  }
}

/** Whether a note step's stdout is the binary's `{run, <key>: string[]}`. @param {unknown} stdout @param {string} [key] @returns {boolean} */
function noteLanded(stdout, key = 'kept') {
  /** @type {unknown} */
  let v
  try {
    v = JSON.parse(String(stdout))
  } catch {
    return false
  }
  const kept = isObject(v) ? v[key] : null
  return Array.isArray(kept) && kept.every(n => typeof n === 'string')
}

/** A throw's first words. @param {unknown} e */
const threwText = e => String(/** @type {{ message?: unknown } | null} */ (e)?.message ?? e).slice(0, 160)

/**
 * Why a note step that ran did not land: its exit and stderr, or the stdout that was not the binary's answer.
 * @param {Record<string, unknown>} got @param {string} [key] @returns {string}
 */
function unlanded(got, key = 'kept') {
  if (got['exitCode'] === 0) return `its answer was not the binary's {run, ${key}}: ${JSON.stringify(String(got['stdout'] ?? '').slice(0, 120))}`
  const stderr = String(got['stderr'] ?? '')
    .trim()
    .slice(0, 200)
  return stderr || `exit ${String(got['exitCode'])}`
}

/**
 * The note step of the run `run` of the kind `kind`: `craft <kind> note --observed` run by a service step; whether it
 * landed — a step that died, threw, ran into the usage limit, failed or answered off its schema said in the log, its
 * observations still going with the submit. A throw is never raised: the sandbox's words for a spent budget are not
 * known to tell it apart, and the submit's own step meets the same budget and raises it.
 * @param {Serve} serve @param {(message: string) => void} say @param {string} kind @param {string} bin @param {string} run
 * @returns {Keep}
 */
export const noteStep = (serve, say, kind, bin, run) => async observed => {
  const cmd = stepCommands(kind).note(bin, run, observed)
  const lost = (/** @type {string} */ why) =>
    say(`⚠️ the round's observations could not be kept in the run (${why}); the submit still carries them, but a Workflow cut before it loses them`)
  /** @type {unknown} */
  let got
  try {
    got = await serve('step:note', 'Agents', servicePrompt(`Run exactly this one command:\n\n${cmd}`), cmd)
  } catch (e) {
    lost(`its agent threw: ${threwText(e)}`)
    return false
  }
  if (!isObject(got)) {
    lost('its agent died')
    return false
  }
  if (typeof got['limit'] === 'string') {
    say(
      `⛔ usage limit reached (${got['limit']}) before the round's observations were kept in the run; the submit still carries them, but a Workflow cut before it loses them`,
    )
    return false
  }
  if (got['exitCode'] === 0 && noteLanded(got['stdout'])) return true
  lost(unlanded(got))
  return false
}

/**
 * The round's observations (`observed`) set aside in the run `run` of the kind `kind` when its submit found another
 * process holding it: `craft <kind> note --aside`, which takes no lock, so the next step that takes the run's answers
 * takes them too and the run never reads as a full one. What became of them, as the busy answer says it ('' with
 * none); a step that died, threw or failed is said, never raised.
 * @param {Serve} serve @param {string} kind @param {string} bin @param {string} run @param {string} observed
 * @returns {Promise<string>}
 */
export async function asideStep(serve, kind, bin, run, observed) {
  if (!observed) return ''
  const cmd = stepCommands(kind).aside(bin, run, observed)
  const lost = (/** @type {string} */ why) =>
    `This round's observations could not be set aside in the run (${why}): its resume will not say how this round ran weaker than asked.`
  /** @type {unknown} */
  let got
  try {
    got = await serve('step:aside', 'Submit', servicePrompt(`Run exactly this one command:\n\n${cmd}`), cmd)
  } catch (e) {
    return lost(`its agent threw: ${threwText(e)}`)
  }
  if (!isObject(got)) return lost('its agent died')
  if (typeof got['limit'] === 'string') return lost(`usage limit reached: ${got['limit']}`)
  if (got['exitCode'] === 0 && noteLanded(got['stdout'], 'aside')) return "This round's observations were set aside in the run for its resume."
  return lost(unlanded(got, 'aside'))
}

/**
 * The task runner of one run (integrations/shared/cli-review-task.mjs) whose observations are kept in the run as a
 * weaker run arises, through `keep`, none once `stopped()`: `begin(round)` as the round's tasks go out, `observed(round)`
 * — the round's `--observed`, its observations then forgotten — once every note step is done or `waitMs` has passed,
 * `submitted()` once a submit read back a step.
 * @param {Sandbox} sb @param {() => boolean} stopped @param {Keep} keep @param {{ waitMs?: number }} [opts]
 */
export function keptTasks(sb, stopped, keep, { waitMs = NOTE_WAIT_MS } = {}) {
  let round = 0
  const keeper = noteKeeper(keep, stopped)
  const tasks = taskRunner(sb, stopped, () => keeper.want(observedArg(round, tasks.observed())))
  return {
    run: tasks.run,
    /** @param {number} r */
    begin: r => {
      round = r
    },
    /** @param {number} r @returns {Promise<string>} */
    observed: async r => {
      const wait = makeDeadlineBudget(waitMs)
      try {
        const late = await Promise.race([keeper.drained().then(() => false), wait.hit.then(() => true)])
        if (late)
          sb.log(
            `⚠️ round ${String(r)}: a note step had not answered in ${String(Math.round(waitMs / 1000))}s — the submit goes on and carries the observations itself`,
          )
      } finally {
        wait.dispose()
      }
      return observedArg(r, tasks.take())
    },
    submitted: () => keeper.submitted(),
  }
}
