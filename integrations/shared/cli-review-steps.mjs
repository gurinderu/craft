// The Claude Code driver of the CLI's step protocol (integrations/claude-code/src/review.js; realm @nick/craft, node #453): the `craft`
// binary decides what a review needs and starts no agent, this driver runs the agents each step hands out and
// hands their answers back. It holds no review logic: what to ask, of which model, in which shape, and what the
// answers mean are all the binary's. The sandbox reads no file and spawns no process (#134), so a service agent runs
// the binary and returns its small JSON verbatim; the prompts, schemas and answers themselves travel as files in the
// run directory — each task's agent reads its prompt file and writes its answer file — so no model copies them.
// The binary files the run's telemetry itself — a checkpoint as each of its phases ends, the record when the run
// finishes, written by its own store writer (realm @nick/craft, nodes #456, #539, #551) — told by each submit what only
// the driver sees: the task agents dispatched and the output tokens spent. The driver has the binary file only the
// record of a run it never finished (integrations/shared/cli-review-record.mjs); it gets the binary and the plugin root
// as every kind's driver does (integrations/shared/cli-step-binary.mjs).
import { binAndRoot } from './cli-step-binary.mjs'
import { servicePrompt, serveWith, serviceOf } from './cli-step-service.mjs'
import { asideStep, keptTasks, noteStep } from './cli-step-noted.mjs'
import { cliRecorder } from './cli-review-record.mjs'
import { finishedAnswer, resumeHint, stoppedAnswer, unreadAnswer } from './cli-review-verdict.mjs'
import { visibleLines } from './visible-text.mjs'
import { runClock } from './cli-review-clock.mjs'
import { viaName } from './cli-review-keys.mjs'
import { argsIssued, argsPrompt, argumentRefused, givenOf, withArgs } from './cli-step-args.mjs'
import { MAX_ROUNDS, commentCommand, recoverCommand, startCommand, submitCommand } from './cli-review-commands.mjs'
import { STOPPED, hostLogOf, isObject, readStep } from './cli-review-step.mjs'
import { endingUnread } from './cli-review-ended.mjs'
import { endedAs } from './cli-review-recovered.mjs'
import { recoveredOf } from './cli-step-recover.mjs'
import { harnessRefused, harnessStop } from './cli-review-refusal.mjs'
import { GATE_TIMEOUT, gateAnswer, gateShell } from './cli-review-gate.mjs'
import { dispatchTasks, stepRounds } from './cli-step-loop.mjs'
import { pageCommand, readPaged, unreadRun } from './cli-review-paged.mjs'
import { telemetryLostSection } from './review-coverage.mjs'
import { normalizeArgs } from './workflow-args.mjs'
import { runBudget } from './run-budget.mjs'
import { UNKNOWN_COMPLETION, recoveryFailure, seenOf, stopRead } from './cli-review-stop.mjs'
import { busyOf, busyRead, busyText } from './cli-step-busy.mjs'

/**
 * What the driver reads of the review engine's arguments before the binary judges them whole: what every kind's driver
 * reads (integrations/shared/cli-step-args.mjs), the parent engine (`_via`, '' none) and which command runs — the gate
 * alone (`gateOnly=true`) or a finished run's publication (`run=` with `comment=true`).
 * @typedef {import('./cli-step-args.mjs').Given & { via: string, gateOnly: boolean, comment: boolean }} Options
 */
/** @typedef {import('./cli-review-step.mjs').Step} Step */
/** @typedef {import('./cli-review-step.mjs').Finished} Finished */
/** @typedef {import('./cli-step-service.mjs').Serve} Serve */
/** @typedef {(prompt: string, opts?: Record<string, unknown>) => Promise<unknown>} Agent */
/** @typedef {{ args: unknown, agent: Agent, parallel: <T>(thunks: Array<() => Promise<T>>) => Promise<Array<T | null>>, phase: (title: string) => void, log: (message: string) => void, budget?: { spent: () => number | null } }} Sandbox */

// The start fetches the source of each integration point the reviewer's profile names (craft init) on its first
// run at that revision, within its own budget of 240 s (cli/crates/craft-review/src/sources/runner.rs), and beside it
// runs the mechanical gate's tools — clippy, semgrep, nix flake check, statix, deadnix — within theirs of 300 s
// (cli/crates/craft-review/src/gate.rs): longer than a Bash call's default two minutes allow, and inside this timeout.
// A submit may file the run's telemetry — a stopped part's record, a checkpoint and the record, each waiting at most 45 s
// on the store's index lock (cli/crates/craft-store/src/lock.rs) — and post the findings on the PR within 75 s
// (cli/crates/craft-review/src/publish/gh.rs), 210 s in all; the one that ends the lens rounds first waits on the
// change's mutants, at most five minutes in a submit of this driver (cli/crates/craft-review/src/gate/mutants/wait.rs,
// STEP; realm @nick/craft, node #948): the longest Bash call there is.
const SUBMIT_TIMEOUT =
  "in one Bash call with a timeout of 600000 ms (it may wait on the change's mutants, file the run's telemetry and post review comments on the PR)"
const START_TIMEOUT =
  "in one Bash call with a timeout of 600000 ms (it may fetch the source of each integration point the reviewer's profile names, and may build and lint the branch for the mechanical gate)"

/**
 * The step that runs `cmd` (integrations/shared/cli-review-commands.mjs) handed the engine's arguments on its stdin,
 * within `timeout`, and the command as it is issued, for naming a refused one; `stdout` what it prints, by default a
 * step that may be paged.
 * @param {string} cmd @param {Options} o @param {string} timeout @param {string} [stdout] @returns {[string, string]}
 */
const withEngineArgs = (cmd, o, timeout, stdout = STEP) => [argsPrompt(withArgs(cmd, o.json), timeout, stdout), argsIssued(cmd)]

/**
 * The step that runs a submit or a comment (integrations/shared/cli-review-commands.mjs), `cmd` its command: with `--resume`
 * (`run=`) an answer still missing is handed out again, not counted as a failed attempt; a task `--observed` past its
 * deadline the binary fails at once. @param {string} cmd @returns {string}
 */
const submitPrompt = cmd => servicePrompt(`Run exactly this one command, ${SUBMIT_TIMEOUT}:\n\n${cmd}`, STEP)

/**
 * The submit's step, its command named to `serve`. @param {Serve} serve @param {string} label @param {string} title
 * @param {Parameters<typeof submitCommand>} parts @returns {Promise<unknown>}
 */
function submitStep(serve, label, title, ...parts) {
  const cmd = submitCommand(...parts)
  return paged(serve, label, title, parts[0], serve(label, title, submitPrompt(cmd), cmd))
}

/** A page's lines, as the service agent is told them. */
const PAGE_LINES =
  "exactly three lines: the craft-out line, the page's one body line copied whole, character for character, never split, wrapped or trimmed however long it is, and the craft-page line"
/** What a paged command prints: its step whole on one line, or its first page, framed (integrations/shared/cli-review-paged.mjs). */
const STEP = `either one line of JSON or, when the step is paged, ${PAGE_LINES} —`
/** What a page step prints (integrations/shared/cli-review-paged.mjs). */
const PAGE = `${PAGE_LINES} —`

/**
 * A paged command's step read whole: its answer `got`, then the rest of its step a page at a time, each page its own
 * step running `craft review page` (integrations/shared/cli-review-paged.mjs; realm @nick/craft, node #625).
 * @param {Serve} serve @param {string} label @param {string} title @param {string} bin @param {Promise<unknown>} got
 * @returns {Promise<unknown>}
 */
async function paged(serve, label, title, bin, got) {
  return readPaged(await got, (run, from) => {
    const cmd = pageCommand(bin, run, from)
    return serve(`${label}:page`, title, servicePrompt(`Run exactly this one command:\n\n${cmd}`, PAGE), cmd)
  })
}

/**
 * The step a resumed run (`run`) goes on from: the binary's submit over the run directory, which hands a stopped run's
 * held tasks out again and reads an interrupted one's answer files. Only the binary's own refusal — the command ran
 * and exited 1, the exit of every error it reports: no state.json of its current format, a finished run, or a
 * checkout whose HEAD or tracked files moved since the run started — is a run that cannot be resumed, said in the
 * binary's own words, and `refused` says so, so no resume of it is offered. A command cut off (a timeout's 124, a
 * signal's 128 and above) or a service agent that died (under the account's limit agent() usually comes back null with
 * no text, realm @nick/craft, #300) or ran into the limit is reported as itself.
 * Another process holding the run is no refusal: its resume never ran, and the run is read busy.
 * @param {string} run @param {unknown} got @param {string} [done]  what the binary refused to do with the run
 * @returns {{ step: Step } | { error: string, harness?: string, refused?: true, busy?: import('./cli-step-busy.mjs').Busy }}
 */
function resumed(run, got, done = 'resumed') {
  const busy = busyRead(got)
  if (busy) return busy
  const read = readStep(got)
  // A command the harness refused never ran: the run can still be resumed (realm @nick/craft, node #485).
  if (!('error' in read) || 'harness' in read || !isObject(got) || got['exitCode'] !== BINARY_REFUSED) return read
  const why = String(got['stderr'] ?? '')
    .trim()
    .replace(/^craft: /, '')
    .slice(0, 400)
  return { error: `run=${JSON.stringify(run)} cannot be ${done}: ${why || read.error}`, refused: true }
}

/** The exit of a `craft` command that reported an error (main.rs: `ExitCode::FAILURE`). */
const BINARY_REFUSED = 1

/**
 * Why the run stopped, where it stood only as the binary reports it (`standing`, '' when it reports none: the driver's
 * own count of steps is no round of the review; realm @nick/craft, node #485), and, whenever a run directory is known,
 * where it is and how to resume it: the account's limit often leaves no text at all, so no error is told apart here but
 * the harness's refusal and the limit's note, which already says the run stopped.
 * @param {string} standing @param {{ error: string, harness?: string }} read @param {string} run  the run directory,
 *   '' when none is known @param {string} bin  the binary as the commands spell it
 * @returns {string}
 */
function stoppedAt(standing, read, run, bin) {
  const reports = standing ? ` (the binary reports ${standing})` : ''
  if (read.harness !== undefined) return `review stopped${reports}: ${harnessStop(read.harness, bin, run)}`
  // The limit's note says itself that the run stopped, in the words a parent reads a nested run's stop by
  // (limitInReport): it is told once, as the binary's own line tells it (realm @nick/craft, node #688).
  const said = read.error.startsWith(STOPPED) ? `${read.error}${reports}` : `review stopped${reports}: ${read.error}`
  return `${said}.${run ? ` The run is in ${run}. ${resumeHint(run)}` : ''}`
}

/** @typedef {import('./cli-review-ended.mjs').Brief} Brief */
/** @typedef {import('./cli-review-stop.mjs').Why} Why */
/** @typedef {{ finished: Finished } | { stopped: string, why: Why } | { unknown: string } | { unrecorded: string } | { unread: Brief } | { refused: Array<[string, string]> } | { busy: string }} Ending  busy: another process held the run, nothing taken, filed or marked — to be tried again; stopped: why the run stopped, and how its record is filed; refused: the binary refused the engine's arguments before any work, each with its class; unknown: recovery failed without establishing completion; unrecorded: the binary finished the run but left nothing to file its record from; unread: the binary ended it, but only its brief status could be read */
/** @typedef {import('./cli-review-recovered.mjs').Recovery} Recovery */
/** @typedef {ReturnType<typeof cliRecorder>} Recorder */
/** @typedef {import('./cli-step-loop.mjs').Rounds<Exclude<Step, Finished>, Finished, Ending>} Rounds  the review's part of the step rounds */

/**
 * The run of one review, then its answer — the verdict block, and the telemetry section when a write did not land. A
 * run the binary finished was filed by the binary itself (`filing` on its steps); only one the binary never finished
 * — its step unreadable, the round backstop, a resume refused — is filed here, INCOMPLETE, into the run directory the
 * binary's checkpoints went to. The engine's arguments the binary refused before anything ran file only their refusal.
 * A nested run (`_via`) tells the binary and its records no output tokens: the pool is the turn's, shared with its
 * siblings and its parent, whose own record covers it.
 * @param {Sandbox} given @param {string} craftVersion @returns {Promise<string>}
 */
export async function runCliReview(given, craftVersion) {
  // Spelled once where it is returned: the paths, refs and notes it carries decode from the binary's JSON as the
  // reviewed repository wrote them (realm @nick/craft, node #884).
  return visibleLines(await reviewAnswer(given, craftVersion))
}

/** {@link runCliReview}'s answer, before it is spelled. @param {Sandbox} given @param {string} craftVersion @returns {Promise<string>} */
async function reviewAnswer(given, craftVersion) {
  const o = reviewGiven(normalizeArgs(given.args, given.log))
  const sb = o.via ? { ...given, budget: runBudget(undefined) } : given
  const { limit, service } = serviceOf(sb)
  const serve = serveWith(service, limit)
  const one = oneStep(sb, o, craftVersion, serve)
  if (one) return one
  // The task agents counted for the binary's runtimeStats, read off its steps.
  const clock = runClock()
  const recorder = cliRecorder(sb, { craftVersion, repo: o.repo, run: o.run, via: o.via, serve })
  const ending = await drive({ ...sb, limit, clock }, o, craftVersion, service, recorder)
  if (!('stopped' in ending)) return endedAnswer(sb, ending, recorder)
  sb.phase('Record')
  // Filed from the run's directory when there is one: the binary keys it to the repository the run reviews.
  await recorder.file(ending.why)
  return withNotes(stoppedAnswer(ending.stopped), [recorder.notes()])
}

/**
 * What the driver reads of the review engine's arguments `a`; the binary judges them whole.
 * @param {Record<string, unknown>} a @returns {Options}
 */
const reviewGiven = a => ({ ...givenOf(a), via: viaName(a['_via']) ?? '', gateOnly: a['gateOnly'] === true, comment: a['comment'] === true })

/**
 * The answer of a run that did not stop short — finished, its last step lost, read only by its brief status, or an
 * argument its start refused — none of which is filed INCOMPLETE here.
 * @param {Sandbox} sb @param {Exclude<Ending, { stopped: string, why: Why }>} ending @param {Recorder} recorder
 * @returns {Promise<string>}
 */
async function endedAnswer(sb, ending, recorder) {
  if ('finished' in ending) return withNotes(finishedAnswer(ending.finished), [recorder.settled(ending.finished)])
  if ('unknown' in ending) return withNotes(stoppedAnswer(ending.unknown), [UNKNOWN_COMPLETION, recorder.notes()])
  // Never an INCOMPLETE record of a run the binary finished: its record is said missing.
  if ('unrecorded' in ending) return withNotes(stoppedAnswer(`review lost the run's last step: ${ending.unrecorded}`), [recorder.missing(ending.unrecorded)])
  if ('unread' in ending) return withNotes(unreadAnswer(ending.unread), [unreadNotes(ending.unread, recorder)])
  // Another process held the run: nothing is filed, and the session is told to try again.
  if ('busy' in ending) return withNotes(stoppedAnswer(ending.busy), [recorder.notes()])
  return refusedAnswer(sb, recorder, ending.refused)
}

/**
 * The notes of a run read only by its brief status: the telemetry section, and — when the binary finished it but its
 * record did not land — that loss, and how to file it again.
 * @param {Brief} b @param {Recorder} recorder @returns {string}
 */
function unreadNotes(b, recorder) {
  if (!b.done || b.record === 'filed') return recorder.notes()
  const lost = recorder.missing(`the craft binary finished the run but its record did not land (${b.record || 'none attempted'})`)
  return `${lost}The run record can be filed again: ${resumeHint(b.run).replace(/^To resume it once agents can answer again: /, '')}`
}

/**
 * The gate alone (`gateOnly`): the binary got as for a review, then `craft review gate`, its answer the verdict block
 * and the gate's section. It opens no run, so a gate that ran files nothing: the parent that asked for it carries the
 * gate in its own record (realm @nick/craft, node #150). Engine arguments the binary refuses file their INCOMPLETE
 * (argument refused) record apart from any run, as every refusal does (refusedBefore).
 * @param {Sandbox} sb @param {Options} o @param {string} craftVersion @param {Serve} serve @returns {Promise<string>}
 */
async function gateAlone(sb, o, craftVersion, serve) {
  sb.log(`review ${craftVersion}: the mechanical gate alone over ${o.repo || 'the session checkout'}`)
  sb.phase('Start')
  // A given craftBin runs as it is: a gate that ran files nothing, so no plugin root is located for a record — a
  // refusal of its arguments is filed through that binary alone, with no plugin root.
  const where = o.craftBin !== null && !o.craftRoot ? { bin: o.craftBin, root: '' } : await binAndRoot('review', o, craftVersion, serve)
  if ('incomplete' in where) return stoppedAnswer(where.incomplete)
  const got = await serve('step:gate', 'Start', ...withEngineArgs(gateShell(where.bin), o, GATE_TIMEOUT, 'one JSON value'))
  const refused = argumentRefused(got)
  if (refused) return refusedBefore(sb, { craftVersion, serve }, o, where, refused)
  const read = gateAnswer(got)
  if ('answer' in read) return read.answer
  // The gate opens no run, so there is none to resume (realm @nick/craft, node #485).
  return stoppedAnswer(`review's gate did not run: ${read.harness === undefined ? read.error : harnessRefused(read.harness, where.bin)}`)
}

/**
 * The runs that are one binary command rather than a review's loop: the gate alone, and a finished run published on its
 * PR; null for a review.
 * @param {Sandbox} sb @param {Options} o @param {string} craftVersion @param {Serve} serve @returns {Promise<string> | null}
 */
function oneStep(sb, o, craftVersion, serve) {
  if (o.gateOnly) return gateAlone(sb, o, craftVersion, serve)
  return o.run && o.comment ? publishAfter(sb, o, craftVersion, serve) : null
}

/**
 * A finished run's findings published on its PR after the fact (`run=` with `comment=true`; realm @nick/craft, node
 * #270): the binary's `craft review comment` sorts and posts them as a run started with comment does when it finishes,
 * and amends the run's record itself, so the driver files nothing when it ran — not even when it refuses the run (a run
 * not finished, uncommitted work, a PR head that moved over a defect's line), which it says in its own words. Only
 * engine arguments it refuses before any work file their INCOMPLETE (argument refused) record, apart from the run
 * (refusedBefore).
 * @param {Sandbox} sb @param {Options} o @param {string} craftVersion @param {Serve} serve @returns {Promise<string>}
 */
async function publishAfter(sb, o, craftVersion, serve) {
  sb.log(`review ${craftVersion}: publishing the findings of the finished run ${o.run} on its PR`)
  sb.phase('Start')
  const where = await binAndRoot('review', o, craftVersion, serve)
  if ('incomplete' in where) return stoppedAnswer(where.incomplete)
  if (where.note) sb.log(where.note)
  const comment = commentCommand(where, o.run)
  const got = await paged(serve, 'step:comment', 'Submit', where.bin, serve('step:comment', 'Submit', ...withEngineArgs(comment, o, SUBMIT_TIMEOUT)))
  const refused = argumentRefused(got)
  if (refused) return refusedBefore(sb, { craftVersion, serve }, o, where, refused)
  const read = resumed(o.run, got, 'published on its PR')
  // The comment ran when only a page step of its step stopped — a refusal there included: what it posted is unknown.
  if ('error' in read) return unreadRun(got) === null ? unpublished(o.run, read, where.bin) : unknownPublication(o.run, read.error)
  if (!read.step.done) return unknownPublication(o.run, `the binary answered with no finished run: ${JSON.stringify(read.step).slice(0, 200)}`)
  const lost = read.step.filing?.lost ?? []
  for (const line of lost) sb.log(`⚠️ telemetry: ${line}`)
  return withNotes(finishedAnswer(read.step), [telemetryLostSection(lost)])
}

/**
 * The answer for a publication whose step brought no finished run back: refused by the harness, the command never ran,
 * so nothing was posted (realm @nick/craft, node #485); another process holding the run, so the publication never ran;
 * refused by the binary, said in its words; otherwise unknown.
 * @param {string} run @param {{ error: string, harness?: string, refused?: true, busy?: import('./cli-step-busy.mjs').Busy }} read
 * @param {string} bin  the binary as the commands spell it @returns {string}
 */
function unpublished(run, read, bin) {
  if (read.harness !== undefined) return `## Verdict\n\n⚠️ Nothing was posted on the PR — ${harnessRefused(read.harness, bin)}`
  if (read.busy)
    return `## Verdict\n\n⚠️ Nothing was posted on the PR — ${busyText('review', read.busy, `Publish it again with \`craft:review run=${run} comment=true\`.`)}`
  return read.refused ? `## Verdict\n\n⚠️ Nothing was posted on the PR — ${read.error}${notFinishedHint(run, read.error)}` : unknownPublication(run, read.error)
}

/**
 * For a run the binary says has not finished — stopped or interrupted —, the two moves in the Workflow's words; '' else.
 * @param {string} run @param {string} error @returns {string}
 */
const notFinishedHint = (run, error) =>
  /has not finished/.test(error)
    ? ` — resume it with the Workflow \`craft:review run=${run}\` alone, then publish its findings with \`run=${run} comment=true\`.`
    : ''

/**
 * A publication whose step was lost — cut off, its agent dead, its output unreadable, or a page of its step stopped,
 * the harness's refusal of a page step included — after the binary may have posted: the outcome is said unknown, with
 * why and where to read it.
 * @param {string} run @param {string} error @returns {string}
 */
const unknownPublication = (run, error) =>
  `## Verdict\n\n⚠️ review lost the publication's step (${error}): whether anything was posted on the PR is unknown. Check the PR for comments carrying the craft-finding marker, and the run's state with \`craft review status --run '${run.replace(/'/g, "'\\''")}'\` (its \`filing\` and its report's PR comments section); running run= with comment=true again posts nothing twice.`

/** `answer`, then each note that says something. @param {string} answer @param {string[]} notes @returns {string} */
function withNotes(answer, notes) {
  const said = notes.filter(Boolean).join('\n\n')
  return said ? `${answer}\n\n${said}` : answer
}

/**
 * The engine's arguments the binary refused in a command that opens no run — the gate alone, a publication —, filed
 * through the binary that refused them.
 * @param {Sandbox} sb @param {{ craftVersion: string, serve: Serve }} run @param {Options} o
 * @param {{ bin: string, root: string, recordRoot?: string }} where @param {Array<[string, string]>} refused @returns {Promise<string>}
 */
function refusedBefore(sb, { craftVersion, serve }, o, where, refused) {
  const recorder = cliRecorder(sb, { craftVersion, repo: o.repo, via: o.via, serve })
  recorder.at(where.recordRoot || where.root, where.bin)
  return refusedAnswer(sb, recorder, refused)
}

/**
 * What the binary refused, filed — the first one's class in `notRun` —, then the answer saying what was refused.
 * @param {Sandbox} sb @param {Recorder} recorder @param {Array<[string, string]>} refused @returns {Promise<string>}
 */
async function refusedAnswer(sb, recorder, refused) {
  sb.phase('Record')
  await recorder.refusal(refused[0]?.[1] ?? '')
  return withNotes(stoppedAnswer(refused.map(([why]) => why).join(' ')), [recorder.notes()])
}

/** @typedef {Sandbox & { limit: ReturnType<typeof import('./cli-review-limit.mjs').limitWatch>, clock: ReturnType<typeof runClock> }} Watched */

/**
 * The whole loop: start, then rounds of agents and submits until the binary is done. Fails closed: a step that cannot
 * be read ends the run, saying where; a budget throw propagates. A service step that came back with nothing once the
 * usage limit was seen stopped on it.
 * @param {Watched} sb @param {Options} o @param {string} craftVersion
 * @param {import('./cli-review-record.mjs').Service} service @param {Recorder} recorder
 * @returns {Promise<Ending>}
 */
async function drive(sb, o, craftVersion, service, recorder) {
  const serve = serveWith(service, sb.limit)
  sb.log(`review ${craftVersion}: ${o.craftBin ?? `the released binary ${craftVersion}`} over ${o.repo || 'the session checkout'}`)
  sb.phase('Start')
  const where = await binAndRoot('review', o, craftVersion, serve)
  if ('incomplete' in where) return { stopped: where.incomplete, why: { cause: where.cause } }
  const filedThrough = filedRoot(sb, where, recorder)
  const started = await opening(sb, o, craftVersion, serve, { ...where, filedThrough })
  if ('argument' in started) return { refused: started.argument }
  if ('error' in started) return openingLost(sb, o, where.bin, serve, recorder, started)
  // The record is keyed to the repository the run reviews, which the binary names: a resumed run's, and a start's that
  // reviews elsewhere than the checkout given — craft's own worktree of the PR given (realm @nick/craft, node #517).
  sb.clock.observe(started.step)
  recorder.heard(started.step)
  return rounds(sb, where.bin, started.step, serve, recorder)
}

/**
 * How a run ends whose first step was not read. A resume the binary did not refuse and the harness ran, or a start
 * whose first page named its run, may have gone on, even to the end: the binary is asked before anything is filed, as
 * after a lost submit (realm @nick/craft, nodes #736, #754); a step whose first page named its run ran, even when the
 * harness refused a later page step. A start that named no run, a refused resume and one the harness never ran stop
 * where they are.
 * @param {Watched} sb @param {Options} o @param {string} bin @param {Serve} serve @param {Recorder} recorder
 * @param {{ error: string, harness?: string, refused?: true, run?: string, busy?: import('./cli-step-busy.mjs').Busy }} started @returns {Promise<Ending>}
 */
async function openingLost(sb, o, bin, serve, recorder, started) {
  const ran = started.harness === undefined || started.run !== undefined
  const known = o.run || started.run
  if (started.run) recorder.named(started.run)
  if (known && !started.refused && ran) return afterLost(sb, bin, known, serve, recorder, started)
  // The binary chooses the record's cause from what the driver saw of the start (realm @nick/craft, node #731).
  return { stopped: stoppedAt('', started, runOfStop(started, o), bin), why: { lost: 'start', ...seenOf(started, sb.limit.seen()) } }
}

/**
 * The run directory a stopped opening names: none for a run the binary refused to resume, else the one given. A start
 * whose unread step named its run is recovered through its status, never stopped here (openingLost).
 * @param {{ refused?: true }} started @param {Options} o @returns {string}
 */
const runOfStop = (started, o) => (started.refused ? '' : o.run)

/**
 * The run's first step: a resume's (`resumed`), or a start's, each handed the engine's arguments — or what the binary
 * refused of them before any work (`argument`).
 * @param {Watched} sb @param {Options} o @param {string} craftVersion @param {Serve} serve
 * @param {{ bin: string, root: string, filedThrough: string }} where
 * @returns {Promise<{ step: Step } | { error: string, harness?: string, refused?: true, run?: string, busy?: import('./cli-step-busy.mjs').Busy } | { argument: Array<[string, string]> }>}
 */
async function opening(sb, o, craftVersion, serve, where) {
  if (o.run) {
    const resume = submitCommand(where.bin, o.run, { resume: true, recordRoot: where.filedThrough }, spentSoFar(sb))
    const resumeGot = await paged(serve, 'step:resume', 'Start', where.bin, serve('step:resume', 'Start', ...withEngineArgs(resume, o, SUBMIT_TIMEOUT)))
    const refused = argumentRefused(resumeGot)
    if (refused) return { argument: refused }
    for (const line of hostLogOf(resumeGot)) sb.log(line)
    const resumeRead = resumed(o.run, resumeGot)
    // A resume whose first page named its run ran, though the harness refused a later page step.
    const named = unreadRun(resumeGot)
    return 'error' in resumeRead && named !== null ? { ...resumeRead, run: named } : resumeRead
  }
  const got = await paged(
    serve,
    'step:start',
    'Start',
    where.bin,
    serve('step:start', 'Start', ...withEngineArgs(startCommand(where, craftVersion), o, START_TIMEOUT)),
  )
  const argument = argumentRefused(got)
  if (argument) return { argument }
  for (const line of hostLogOf(got)) sb.log(line)
  const read = readStep(got)
  // A start whose step was paged but not read whole still made its run.
  const run = unreadRun(got)
  return 'error' in read && run !== null ? { ...read, run } : read
}

/**
 * The plugin root the run is filed through, handed to the recorder, and why none was located when it was not.
 * @param {Watched} sb @param {{ bin: string, root: string, recordRoot?: string, note?: string }} where @param {Recorder} recorder
 * @returns {string}
 */
function filedRoot(sb, where, recorder) {
  if (where.note) sb.log(where.note)
  const root = where.recordRoot || where.root
  recorder.at(root, where.bin)
  return root
}

/**
 * What the binary's telemetry is told on a submit: the task agents dispatched so far and the output tokens spent.
 * @param {Watched} sb @returns {{ agents: number, tokens: number | null }}
 */
const spentSoFar = sb => ({ agents: sb.clock.stats().agents, tokens: sb.budget?.spent() ?? null })

/**
 * Rounds of agents and submits from `first` until the binary is done. Once a task agent ran into the usage limit no
 * other is dispatched, and the submit hands the binary its text, which ends the run. Each step's telemetry write —
 * the binary's checkpoint as one of its phases ends — is heard for the answer's notes.
 * @param {Watched} sb @param {string} bin @param {Step} first @param {Serve} serve @param {Recorder} recorder
 * @returns {Promise<Ending>}
 */
async function rounds(sb, bin, first, serve, recorder) {
  // Only the task agents are counted for the record's runtimeStats.agents: the work the review dispatched, as the
  // engine's agents are its review agents; the service steps that run the binary are not.
  // Counted inside the limit's watch, so a call it answers without dispatching once the limit is seen is not.
  // A round's observations are kept in the run as a weaker run arises, so a Workflow cut before its submit still reads
  // as weaker than asked once resumed (integrations/shared/cli-step-noted.mjs; realm @nick/craft, nodes #762, #841).
  const keep = noteStep(serve, sb.log, 'review', bin, first.run)
  const tasks = keptTasks({ ...sb, agent: sb.limit.tasks(sb.clock.counted(sb.agent)) }, () => !!sb.limit.seen(), keep)
  /** @type {Rounds} */
  const review = {
    maxRounds: MAX_ROUNDS,
    dispatch: (step, round) => {
      tasks.begin(round)
      return dispatchTasks(sb, tasks, step, round)
    },
    submit: async (step, round) => {
      sb.phase('Submit')
      if (sb.limit.seen())
        sb.log(`\u26d4 usage limit reached (${sb.limit.seen()}) — no further review agents are dispatched; the run reports what it has as INCOMPLETE`)
      const said = { observed: await tasks.observed(round), limit: sb.limit.seen() }
      const got = await submitStep(serve, `step:submit:${round}`, 'Submit', bin, step.run, said, spentSoFar(sb))
      for (const line of hostLogOf(got)) sb.log(line)
      const busy = busyRead(got)
      if (busy) return { ...busy, busy: { ...busy.busy, kept: await asideStep(serve, 'review', bin, step.run, said.observed) } }
      return readStep(got)
    },
    heard: step => {
      tasks.submitted()
      sb.clock.observe(step)
      recorder.heard(step)
    },
    lost: read => afterLost(sb, bin, first.run, serve, recorder, read),
    gaveUp: step => ({ stopped: `review gave up after ${MAX_ROUNDS} rounds; the run is in ${step.run}. ${resumeHint(step.run)}`, why: { cause: 'rounds' } }),
    finished: step => ({ finished: step }),
  }
  return stepRounds(first, review)
}

/** What came of a recovery held from its brief ask: its first ask ran, and its output was not read whole. */
const AFTER_FIRST =
  "the recovery's first ask ran before it, so it may already have stopped the run, filed its record and marked it — its brief answer, which would say so, was not had"

/**
 * How a run ends whose submit, resume or named start output was lost (`read`): as the binary's recovery says it ended,
 * else stopped where it stands — the record's cause the binary's, from what the driver saw of the lost step; a recovery
 * that failed leaves its completion unknown (realm @nick/craft, nodes #731, #736, #754).
 * @param {Watched} sb @param {string} bin @param {string} run @param {Serve} serve @param {Recorder} recorder
 * @param {{ error: string, harness?: string, busy?: import('./cli-step-busy.mjs').Busy }} read @returns {Promise<Ending>}
 */
async function afterLost(sb, bin, run, serve, recorder, read) {
  // Another process held the run: its step never ran, so nothing is recovered, filed or marked.
  if (read.busy) return { busy: busyText('review', read.busy, resumeHint(run)) }
  const truth = await recovered(sb, bin, run, serve, recorder, seenOf(read, sb.limit.seen()))
  if ('busy' in truth) return { busy: busyText('review', truth.busy, resumeHint(run), truth.after ? AFTER_FIRST : undefined) }
  // A limit first seen while recovering is said in the answer as one seen before it; the record keeps the cause the
  // binary's recovery filed, which an earlier recovery's filing outranks.
  const why = stopRead(read, sb.limit.seen())
  if ('failed' in truth) return { unknown: `${stoppedAt('', why, run, bin)}\n\nStatus recovery failed: ${truth.failed}` }
  if (!('standing' in truth)) return truth
  // A run the binary holds stopped stands in its stop's own words, not in what the driver saw of the lost step.
  return { stopped: stoppedAt(truth.standing, truth.stop ? { error: truth.stop } : why, run, bin), why: truth.why }
}

/**
 * A step whose output could not be read — garbled, cut by the Bash timeout, its agent dead after the command ran —
 * may still have finished the run and filed its record: the binary's recovery (`craft review recover`) reads its
 * status and decides before anything else is filed — a run it ended ends as it left it, its record filed again when it
 * did not land; one it did not end is filed INCOMPLETE there and stands where the status says; one finished with no
 * step kept to file its record from is said so; a status it cannot read leaves completion unknown. An ending that ran
 * but could not be read whole — too large to copy, its page step failed or refused by the harness — is asked again in
 * brief; one not read at all stops the run where it is, its record filed as a lost step's.
 * @param {Watched} sb @param {string} bin @param {string} run @param {Serve} serve @param {Recorder} recorder
 * @param {import('./cli-review-stop.mjs').Seen} seen @returns {Promise<Recovery>}
 */
async function recovered(sb, bin, run, serve, recorder, seen) {
  const ask = (/** @type {boolean} */ brief) => recoverCommand(bin, run, seen, spentSoFar(sb), brief)
  let cmd = ask(false)
  let said = await paged(serve, 'step:recover', 'Submit', bin, serve('step:recover', 'Submit', submitPrompt(cmd), cmd))
  const first = busyOf(said)
  // Another process held the run past the wait: the recovery never ran, nothing read or filed.
  if (first) return { busy: first }
  if (endingUnread(said)) {
    cmd = ask(true)
    said = await serve('step:recover:brief', 'Submit', servicePrompt(`Run exactly this one command, ${SUBMIT_TIMEOUT}:\n\n${cmd}`), cmd)
    // Held from the brief ask only: the first ask ran, and may have filed and marked the run's stop.
    const held = busyOf(said)
    if (held) return { busy: held, after: true }
  }
  const failed = recoveryFailure(said, cmd)
  if (failed) return { failed: failed.harness === undefined ? failed.error : harnessRefused(failed.harness, bin) }
  const v = recoveredOf(said)
  // The binary could not establish the run's ending: the command that said so is named (realm @nick/craft, node #731).
  if (v?.ending === 'unknown') return { failed: `\`${cmd}\`: ${v.failure}` }
  return endedAs(sb, recorder, v) ?? { standing: '', why: { lost: 'step', ...seen, limit: sb.limit.seen() || seen.limit } }
}
