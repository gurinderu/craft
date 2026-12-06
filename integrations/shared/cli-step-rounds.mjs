// The rounds of a kind of run on the CLI's step protocol that ends in files (integrations/shared/cli-step-driver.mjs;
// realm @nick/craft, nodes #616, #588): the service step that runs one binary command, a step's tasks dispatched (their
// observations kept in the run as a weaker run arises, #762, #841), their answers submitted with what the host saw of them, and a
// lost step recovered by the binary itself (`craft <kind> recover`), which decides how the run ended and files what that
// ending files (#731).
import { stepCommands } from './cli-step-commands.mjs'
import { readStepWith, statusStep } from './cli-step-read.mjs'
import { hostLogOf } from './cli-review-step.mjs'
import { resumeHint } from './cli-step-answer.mjs'
import { servicePrompt } from './cli-step-service.mjs'
import { dispatchTasks } from './cli-step-loop.mjs'
import { harnessRefused } from './cli-review-refusal.mjs'
import { recoveryFailure, seenOf, stopRead } from './cli-review-stop.mjs'
import { recoveredOf } from './cli-step-recover.mjs'
import { busyRead, busyText } from './cli-step-busy.mjs'
import { asideStep } from './cli-step-noted.mjs'

/** @typedef {import('./cli-step-service.mjs').Serve} Serve @typedef {import('./cli-review-steps.mjs').Sandbox} Sandbox */
/** @typedef {import('./cli-step-read.mjs').KindPending} KindPending @typedef {import('./cli-step-read.mjs').KindFinished} KindFinished */
/** @typedef {import('./cli-step-read.mjs').Unread} Unread */
/** @typedef {import('./cli-step-noted.mjs').keptTasks} KeptTasks */
/** @template {KindFinished} F @typedef {import('./cli-step-read.mjs').StepKind<F>} StepKind */
/** @typedef {{ bin: string, root: string }} Where  the binary, and the plugin root its prompts name ('' the binary looks above itself) */
/** @template {KindFinished} F @typedef {{ finished: F } | { stopped: string, why: import('./cli-review-stop.mjs').Why } | { unknown: string } | { unrecorded: string } | { argument: Array<[string, string]> } | { busy: string }} Ending  busy: another process held the run, nothing taken, filed or marked — to be tried again; argument: what the binary refused, each with its class; unrecorded: the binary finished the run, but filing its record again handed out work instead — nothing filed */
/** @typedef {{ seen: () => string, spent: () => number | null }} Watch  the usage limit the driver saw ('' none), and the output tokens it saw spent (null none) */

// A submit may file the record, waiting at most 45 s on the store's index lock (cli/crates/craft-store/src/lock.rs):
// past a Bash call's default two minutes, so five with headroom.
export const SUBMIT_TIMEOUT = "in one Bash call with a timeout of 300000 ms (it may file the run's record)"

/** A service step that runs `cmd`. @param {Serve} serve @param {string} label @param {string} title @param {string} cmd @param {string} timeout */
export const runCommand = (serve, label, title, cmd, timeout) => serve(label, title, servicePrompt(`Run exactly this one command, ${timeout}:\n\n${cmd}`), cmd)

/** Why a read failed, the harness's refusal said as one. @param {string} kind @param {Unread} read */
export const failureOf = (kind, read) => (read.harness === undefined ? read.error : harnessRefused(read.harness, null, `a \`craft ${kind}\` command`))

/**
 * The kind's part of the step rounds: its tasks dispatched, their answers submitted with what the host saw of them,
 * a lost step recovered by the binary's status.
 * @template {KindFinished} F
 * @param {StepKind<F>} k @param {Sandbox} sb @param {Serve} serve @param {Where} where @param {string} runDir
 * @param {{ tasks: ReturnType<KeptTasks>, limit: Watch }} with_
 * @returns {import('./cli-step-loop.mjs').Rounds<KindPending, F, Ending<F>>}
 */
export function roundsOf(k, sb, serve, where, runDir, { tasks, limit }) {
  const { submit } = stepCommands(k.kind)
  const { bin, root } = where
  return {
    maxRounds: k.maxRounds,
    dispatch: (step, round) => {
      tasks.begin(round)
      return dispatchTasks(sb, tasks, step, round, step.phase || k.kind)
    },
    submit: async (step, round) => {
      sb.phase('Submit')
      const said = { observed: await tasks.observed(round), limit: limit.seen(), craftRoot: root }
      const got = await runCommand(serve, `step:submit:${round}`, 'Submit', submit(bin, step.run, said), SUBMIT_TIMEOUT)
      for (const line of hostLogOf(got)) sb.log(line)
      const busy = busyRead(got)
      if (busy) return { ...busy, busy: { ...busy.busy, kept: await asideStep(serve, k.kind, bin, step.run, said.observed) } }
      return readStepWith(got, k.finished)
    },
    heard: () => tasks.submitted(),
    lost: async lostRead => recovered(k, serve, where, runDir, lostRead, limit),
    gaveUp: step => ({
      stopped: `${k.kind} gave up after ${k.maxRounds} rounds; the run is in ${step.run}. ${resumeHint(k.engine, step.run)}`,
      why: { cause: 'rounds' },
    }),
    finished: step => ({ finished: step }),
  }
}

/**
 * A submit whose output could not be read may still have ended the run: the binary's recovery (`craft <kind> recover`)
 * reads its status before anything is filed. A run it ended ends as it says, its record filed again when it did not
 * land — one whose refile handed out work instead stands unrecorded, nothing filed; one it did not stops where it stands, filed INCOMPLETE there — its cause the binary's, from what the driver saw
 * of the lost step —, to be resumed; a status it could not read, or a recovery that failed, leaves its completion
 * unknown; a recovery not read at all stops the run where it is, its record filed as a lost step's.
 * @template {KindFinished} F
 * @param {StepKind<F>} k @param {Serve} serve @param {Where} where @param {string} runDir @param {Unread} lostRead
 * @param {Watch} limit
 * @returns {Promise<Ending<F>>}
 */
export async function recovered(k, serve, where, runDir, lostRead, limit) {
  // Another process held the run: its step never ran, so nothing is recovered, filed or marked.
  if (lostRead.busy) return { busy: busyText(k.kind, lostRead.busy, resumeHint(k.engine, runDir)) }
  const told = seenOf(lostRead, limit.seen())
  const command = stepCommands(k.kind).recover(where.bin, runDir, told, { tokens: limit.spent(), craftRoot: where.root })
  const got = await runCommand(serve, 'step:recover', 'Submit', command, SUBMIT_TIMEOUT)
  // Another process held the run past the wait: the recovery never ran, nothing read or filed.
  const held = busyRead(got)
  if (held) return { busy: busyText(k.kind, held.busy, resumeHint(k.engine, runDir)) }
  const v = recoveredOf(got)
  const ended = v ? endedAs(k, runDir, v) : null
  if (ended) return ended
  // A limit first seen while recovering is said in the answer as one seen before it; the record keeps the cause the
  // binary's recovery filed, which an earlier recovery's filing outranks.
  const seen = seenOf(lostRead, limit.seen())
  const read = stopRead(lostRead, seen.limit)
  // A finished run whose refile handed out work instead is not finished, and nothing is filed for it.
  if (v?.ending === 'unrecorded') return { unrecorded: stoppedText(k, runDir, { error: `${failureOf(k.kind, read)}; ${v.why ?? UNFILED}` }, null) }
  return notEnded(k, runDir, { got, command, v }, read, seen)
}

/** Why a finished run with no record stands unrecorded when the binary named no reason. */
const UNFILED = 'the binary finished the run, but its record was not filed'

/**
 * A run the binary did not end, or whose ending it did not establish: stopped where it stands, filed by the binary's
 * recovery or as a lost step's; unknown when the recovery failed.
 * @template {KindFinished} F
 * @param {{ kind: string, engine: string }} k @param {string} runDir
 * @param {{ got: unknown, command: string, v: import('./cli-step-recover.mjs').Recovered | null }} said  the recovery's output
 * @param {Unread} read  the lost step's read, as the answer says it @param {import('./cli-review-stop.mjs').Seen} seen
 * @returns {Ending<F>}
 */
function notEnded(k, runDir, { got, command, v }, read, seen) {
  const stood = v?.ending === 'stopped' ? v : null
  const text = stoppedText(k, runDir, read, stood?.phase ?? null)
  const failure = failureIn(k, got, command, v)
  if (failure !== null) return { unknown: `${text}\n\nStatus recovery failed: ${failure}` }
  return { stopped: text, why: stood ? { filed: stood.filed } : { lost: 'step', ...seen } }
}

/**
 * Why the run stopped, at the phase the binary reports (`reported`, null when it reports none), where it is and how to
 * resume it. @param {{ kind: string, engine: string }} k @param {string} runDir @param {Unread} why @param {string | null} reported
 * @returns {string}
 */
function stoppedText(k, runDir, why, reported) {
  const standing = reported === null ? '' : ` (the binary reports the ${reported || 'current'} phase)`
  const note = failureOf(k.kind, why)
  const stopped = note.startsWith('stopped: ') ? `${note}${standing}` : `${k.kind} stopped${standing}: ${note}`
  return `${stopped}. The run is in ${runDir}. ${resumeHint(k.engine, runDir)}`
}

/**
 * Why the recovery established no ending: the command failed or the harness refused it, or the binary could not read
 * the run's status; null when neither (realm @nick/craft, node #731).
 * @param {{ kind: string }} k @param {unknown} got @param {string} command @param {import('./cli-step-recover.mjs').Recovered | null} v
 * @returns {string | null}
 */
function failureIn(k, got, command, v) {
  const failed = recoveryFailure(got, command)
  if (failed) return failureOf(k.kind, failed)
  // The binary could not establish the run's ending: the command that said so is named.
  return v?.ending === 'unknown' ? `\`${command}\`: ${v.failure}` : null
}

/**
 * The ending of a run the binary ended — its step — or whose start a stop cut short during the gate; null for any other.
 * @template {KindFinished} F
 * @param {StepKind<F>} k @param {string} runDir @param {import('./cli-step-recover.mjs').Recovered} v @returns {Ending<F> | null}
 */
function endedAs(k, runDir, v) {
  if (v.ending === 'finished') {
    const ended = statusStep(v.step, k.finished)
    return 'error' in ended ? null : { finished: ended.step }
  }
  // A start a stop cut short during its gate opened no lens, and no resume runs the gate again.
  if (v.ending !== 'stopped' || !v.gateCut) return null
  return {
    stopped: `${k.kind} stopped: its start was cut short while the mechanical gate ran, so no lens ran, and a resume does not run the gate again. The run is in ${runDir}. Start a new ${k.kind}: launch \`craft:${k.engine}\` again without run=.`,
    why: { filed: v.filed },
  }
}
