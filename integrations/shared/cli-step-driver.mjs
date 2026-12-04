// The Claude Code driver of a kind of run on the CLI's step protocol that ends in files the launching session reads —
// the triage's plan (integrations/claude-code/src/triage-findings.js; realm @nick/craft, node #616), the audit's report
// (integrations/claude-code/src/audit.js; #588): the `craft` binary decides every step, and this driver runs the
// agents each step hands out and hands their answers back, holding none of the kind's logic. The sandbox reads no file
// and spawns no process (#134), so a service agent runs the binary and returns its small JSON verbatim; prompts,
// schemas, answers and what the run ends in travel as files in the run directory. The binary files the run's record
// itself; this driver has it file only that of a run it never finished (integrations/shared/cli-step-record.mjs).
import { normalizeArgs } from './workflow-args.mjs'
import { stepCommands } from './cli-step-commands.mjs'
import { readStepWith } from './cli-step-read.mjs'
import { SUBMIT_TIMEOUT, failureOf, recovered, roundsOf, runCommand } from './cli-step-rounds.mjs'
import { incompleteAnswer, withNotes } from './cli-step-answer.mjs'
import { stepRecorder } from './cli-step-record.mjs'
import { binAndRoot } from './cli-step-binary.mjs'
import { serveWith, serviceOf } from './cli-step-service.mjs'
import { stepRounds } from './cli-step-loop.mjs'
import { keptTasks, noteStep } from './cli-step-noted.mjs'
import { argumentRefused, hostLogOf } from './cli-review-step.mjs'
import { UNKNOWN_COMPLETION, seenOf } from './cli-review-stop.mjs'

/** @typedef {import('./cli-review-steps.mjs').Sandbox} Sandbox @typedef {import('./cli-step-service.mjs').Serve} Serve */
/** @typedef {import('./cli-step-read.mjs').KindPending} KindPending @typedef {import('./cli-step-read.mjs').KindFinished} KindFinished */
/** @typedef {import('./cli-step-read.mjs').KindOptions} KindOptions */
/** @template {KindOptions} O @template {KindFinished} F @typedef {import('./cli-step-read.mjs').StepKind<O, F>} StepKind */
/** @template {KindFinished} F @typedef {import('./cli-step-rounds.mjs').Ending<F>} Ending */
/** @typedef {{ craftRoot: string, repo: string, bin: string, run: string }} At  where the record is filed: the plugin root, the repository, the binary ('' not got) and the run's directory ('' none known) */

/**
 * One run of the kind `k`, then its answer: where what it ended in is, or why there is none.
 * @template {KindOptions} O @template {KindFinished} F
 * @param {Sandbox} sb @param {string} craftVersion @param {StepKind<O, F>} k @returns {Promise<string>}
 */
export async function runCliSteps(sb, craftVersion, k) {
  const read = k.readOptions(normalizeArgs(sb.args, sb.log))
  const none = { craftRoot: '', repo: '', bin: '', run: '' }
  if ('refused' in read)
    return refusedAnswer(
      sb,
      stepRecorder(sb, k.kind, craftVersion, null, () => ({ ...none, root: '' })),
      read.refused,
    )
  const o = read.options
  const { limit, service } = serviceOf(sb)
  const serve = serveWith(service, limit)
  const at = { ...none, craftRoot: o.craftRoot, repo: o.repo, run: o.run }
  const recorder = stepRecorder(sb, k.kind, craftVersion, serve, () => ({ ...at, root: at.craftRoot }))
  return endedAnswer(k, sb, recorder, await drive(k, sb, o, craftVersion, at, { limit, serve }))
}

/**
 * A refusal, filed when the binary's start refused it, then its report. @param {Sandbox} sb @param {ReturnType<typeof stepRecorder>} recorder
 * @param {Array<[string, string]>} refused @param {boolean} [byBinary] @returns {Promise<string>}
 */
async function refusedAnswer(sb, recorder, refused, byBinary = false) {
  sb.phase('Record')
  return withNotes(await recorder.refusal(refused, byBinary), [recorder.notes()])
}

/**
 * The answer of how the run ended; a run the binary never finished filed INCOMPLETE first, by the binary, from its
 * directory when it has one — whose state names the repository a resumed run is over.
 * @template {KindOptions} O @template {KindFinished} F
 * @param {StepKind<O, F>} k @param {Sandbox} sb @param {ReturnType<typeof stepRecorder>} recorder @param {Ending<F>} ending
 * @returns {Promise<string>}
 */
async function endedAnswer(k, sb, recorder, ending) {
  if ('finished' in ending) return k.answer(ending.finished)
  // The `notRun` line of a run whose start the binary refused an argument of: a fixed line, tallied by exact text.
  if ('argument' in ending) return refusedAnswer(sb, recorder, [[ending.argument, `an argument value ${k.kind} cannot use was refused, nothing ran`]], true)
  if ('unknown' in ending) return withNotes(incompleteAnswer(k.title, ending.unknown), [UNKNOWN_COMPLETION, recorder.notes()])
  if ('unrecorded' in ending) return withNotes(incompleteAnswer(k.title, ending.unrecorded), [recorder.notes()])
  sb.phase('Record')
  await recorder.unfinished(ending.why)
  return withNotes(incompleteAnswer(k.title, ending.stopped), [recorder.notes()])
}

/**
 * The binary got, the run started or resumed, then rounds of agents and submits until the binary is done.
 * @template {KindOptions} O @template {KindFinished} F
 * @param {StepKind<O, F>} k @param {Sandbox} sb @param {O} o @param {string} craftVersion @param {At} at  the plugin root, the binary
 *   and the run filled in @param {{ limit: ReturnType<typeof serviceOf>['limit'], serve: Serve }} with  the usage limit's watch and the service step
 * @returns {Promise<Ending<F>>}
 */
async function drive(k, sb, o, craftVersion, at, { limit, serve }) {
  sb.log(`${k.engine} ${craftVersion}: ${o.craftBin ?? `the released binary ${craftVersion}`} over ${o.repo || 'the session checkout'}`)
  const where = await binaryOf(k, sb, o, craftVersion, serve, at)
  if ('stopped' in where) return where
  const watch = { seen: limit.seen, spent: () => sb.budget?.spent() ?? null }
  const first = await opening(k, serve, where, o, craftVersion, watch, sb.log)
  if (!('step' in first)) return first
  at.run ||= first.step.run
  const keep = noteStep(serve, sb.log, k.kind, where.bin, first.step.run)
  const tasks = keptTasks({ ...sb, agent: limit.tasks(sb.agent) }, () => !!limit.seen(), keep)
  return stepRounds(first.step, roundsOf(k, sb, serve, where, first.step.run, { tasks, limit: watch }))
}

/**
 * The binary to run and the plugin root the record is stamped with, filled into `at` — or why the binary was not got.
 * @template {KindOptions} O @template {KindFinished} F
 * @param {StepKind<O, F>} k @param {Sandbox} sb @param {O} o @param {string} craftVersion @param {Serve} serve @param {At} at
 * @returns {Promise<{ bin: string, root: string, recordRoot?: string } | { stopped: string, why: import('./cli-review-stop.mjs').Why }>}
 */
async function binaryOf(k, sb, o, craftVersion, serve, at) {
  sb.phase('Start')
  const where = await binAndRoot(k.kind, o, craftVersion, serve)
  if ('incomplete' in where) return { stopped: where.incomplete, why: { cause: where.cause } }
  if (where.note) sb.log(where.note)
  at.craftRoot ||= where.recordRoot || where.root
  at.bin = where.bin
  return where
}

/**
 * The run's first step — a resume's or a start's —, or how the run ended before any: an argument the binary refused,
 * or a step that could not be read.
 * @template {KindOptions} O @template {KindFinished} F
 * @param {StepKind<O, F>} k @param {Serve} serve @param {{ bin: string, root: string, recordRoot?: string }} where  the binary, the plugin
 *   root its prompts name ('' to let it look above itself) and the one the run is filed through when only that was located
 * @param {O} o @param {string} craftVersion
 * @param {import('./cli-step-rounds.mjs').Watch} limit @param {(message: string) => void} say  logs what the binary asks the driver to
 * @returns {Promise<{ step: KindPending | F } | Ending<F>>}
 */
async function opening(k, serve, where, o, craftVersion, limit, say) {
  const { bin, root } = where
  const got = o.run
    ? await runCommand(serve, 'step:resume', 'Start', stepCommands(k.kind).submit(bin, o.run, { resume: true, craftRoot: root }), SUBMIT_TIMEOUT)
    : await runCommand(serve, 'step:start', 'Start', k.start(bin, o, craftVersion, where.recordRoot || root, root), k.startTimeout(o))
  const argument = o.run ? null : argumentRefused(got, k.kind)
  if (argument) return { argument }
  for (const line of hostLogOf(got)) say(line)
  const first = readStepWith(got, k.finished)
  if (!('error' in first)) return first
  if (o.run) return recovered(k, serve, where, o.run, first, limit)
  // The binary chooses the record's cause from what the driver saw of the start (realm @nick/craft, node #731).
  return { stopped: `${k.kind} stopped: ${failureOf(k.kind, first)}`, why: { lost: 'start', ...seenOf(first, limit.seen()) } }
}
