// The arguments a Claude Code Workflow engine was launched with, as its driver of the CLI's step protocol hands them
// on (realm @nick/craft, node #562): the binary judges them — every argument the kind takes checked and defaulted, or
// refused with why and the class its record files — so the driver reads only what it needs before the binary answers:
// the binary to run, the plugin root, the repository the run's records are keyed to, and which command to run. A value
// it cannot use there is not used, and the binary, once got, refuses it.
import { absolutePath, isObject } from './cli-review-step.mjs'
import { harnessRefusal } from './cli-review-refusal.mjs'
import { shellWord } from './plugin-script.mjs'
import { servicePrompt } from './cli-step-service.mjs'

/**
 * The engine's arguments as the driver holds them: `json` the object whole for the binary; `repo`, `craftRoot` and `run`
 * when each is an absolute path an agent can quote, else ''; `craftBin` that path as a shell word, else null.
 * @typedef {{ json: string, repo: string, craftBin: string | null, craftRoot: string, run: string }} Given
 */

/** What the driver reads of `a` (normalizeArgs' result) before the binary judges it whole. @param {Record<string, unknown>} a @returns {Given} */
export function givenOf(a) {
  const bin = absolutePath(a['craftBin'])
  return {
    json: JSON.stringify(a),
    repo: absolutePath(a['repo']) ?? '',
    craftBin: bin ? shellWord(bin) : null,
    craftRoot: absolutePath(a['craftRoot']) ?? '',
    run: absolutePath(a['run']) ?? '',
  }
}

// The delimiter of the heredoc that hands the binary the engine's arguments on its stdin.
const EOF = 'CRAFT_ENGINE_ARGS'

/** How the service agent copies the arguments: one line of JSON, so no line of it can be the quoted heredoc's delimiter. */
const ARGS_COPIED = "the line between the heredoc's markers copied character for character"

/**
 * `cmd` handed the engine's arguments `json` on its stdin, through a quoted heredoc.
 * @param {string} cmd @param {string} json @returns {string}
 */
export const withArgs = (cmd, json) => `${cmd} --engine-args - <<'${EOF}'\n${json}\n${EOF}`

/**
 * The service step's instruction to run `cmd` (a command `withArgs` built) within `timeout`. @param {string} cmd
 * @param {string} timeout  how it runs, as `in one Bash call with a timeout of … ms (…)` @param {string} [stdout]  what its stdout is
 * @returns {string}
 */
export const argsPrompt = (cmd, timeout, stdout) => servicePrompt(`Run exactly this one command, ${timeout}, ${ARGS_COPIED}:\n\n${cmd}`, stdout)

/** `cmd` as the service agent is asked to issue it, for naming a refused one: the heredoc opened, not copied. @param {string} cmd */
export const argsIssued = cmd => `${cmd} --engine-args - <<'${EOF}'`

/** The exit of a `craft` command that refused an argument before any work, as clap's own usage errors exit (main.rs). */
const ARGUMENT_REFUSED = 2

/**
 * The refusals a command printed (`{"refused":[{why, class}]}`) as `[why, class]` pairs, or null when it printed none.
 * @param {string} stdout @returns {Array<[string, string]> | null}
 */
function printedRefusals(stdout) {
  try {
    /** @type {unknown} */
    const v = JSON.parse(stdout)
    const list = isObject(v) && Array.isArray(v['refused']) ? v['refused'] : []
    const pairs = list.flatMap(r =>
      isObject(r) && typeof r['why'] === 'string' && typeof r['class'] === 'string' ? [/** @type {[string, string]} */ ([r['why'], r['class']])] : [],
    )
    return pairs.length ? pairs : null
  } catch {
    return null
  }
}

/**
 * The class the binary prints for arguments that did not reach it as the JSON object the driver sent
 * (cli/crates/craft-step/src/claude/args.rs, `UNREAD_CLASS`): the heredoc's hand-off garbled them, so the caller's
 * arguments were never judged.
 */
const UNREAD_CLASS = "the engine's arguments did not reach the binary whole, nothing ran"

/**
 * What the binary refused before any work — the command ran and exited 2 —, each with the class its record files: the
 * engine's arguments as it printed them, any other argument said from its stderr in the kind's words; null for any
 * other outcome, a harness refusal included (realm @nick/craft, node #523), and arguments that did not reach the binary
 * whole: their hand-off is the driver's fault, not the caller's argument, so the step is read as lost.
 * @param {unknown} got @param {string} kind  the binary's command, as the class names it @returns {Array<[string, string]> | null}
 */
export function argumentRefused(got, kind) {
  if (!isObject(got) || got['exitCode'] !== ARGUMENT_REFUSED || harnessRefusal(got)) return null
  const listed = typeof got['stdout'] === 'string' ? printedRefusals(got['stdout']) : null
  if (listed?.some(([, cls]) => cls === UNREAD_CLASS)) return null
  if (listed) return listed
  const why = String(got['stderr'] ?? '')
    .trim()
    .replace(/^craft: /, '')
    .slice(0, 600)
  return why ? [[`${kind}: ${why}. Nothing ran.`, `an argument value ${kind} cannot use was refused, nothing ran`]] : null
}
