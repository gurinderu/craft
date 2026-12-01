// The start of the audit on the CLI's step protocol (realm @nick/craft, nodes #588, #759), as shell text for the service
// agent's Bash: `craft audit start` with the engine's arguments, which runs the mechanical gate before any lens; the submit and status every kind shares
// (integrations/shared/cli-step-commands.mjs).
import { shq } from './plugin-script.mjs'
import { flag } from './cli-step-commands.mjs'
import { launchFlags } from './cli-review-keys.mjs'

/** @typedef {import('./cli-audit-options.mjs').AuditOptions} AuditOptions */

/** The longest one foreground Bash call may run: Claude Code's Bash tool takes `timeout` up to 600000 ms there. */
const START_TIMEOUT_MS = 600000
/**
 * The gate's budget the start is given, in seconds, so the gate and the listing of the files fit in that one call: the
 * binary's own default (900 s, for `craft audit run`, which no Bash call bounds) does not.
 */
const GATE_BUDGET_S = 540

/** How the service agent runs the start, which lists and sizes the repository's tracked files and runs the mechanical gate. */
export const auditStartTimeout = () =>
  `in one Bash call with a timeout of ${START_TIMEOUT_MS} ms (it lists and sizes the repository's tracked files, and may build and lint the project for the mechanical gate, up to ${GATE_BUDGET_S} s)`

/**
 * The start: over the repository `o.repo` names (`--cwd`) or the session's checkout, each path given as one `--path`
 * (written `--path=…`, so a path that begins with a dash is not read as a flag), the budgets only when given, the
 * mechanical gate within what the one Bash call leaves it (`--gate-budget`), or none when `o.gate` is false
 * (`--no-gate`), no dimension when `o.dimensions` is false (`--no-dimensions`), the
 * prompts naming the skills under the plugin root `root` (`--craft-root`; a fetched binary finds none above itself, and
 * its lens and verifier prompts would then name no skill file), the run filed under `version` (`--record`) through the
 * plugin root `recordRoot` when one is known.
 * @param {string} bin @param {AuditOptions} o @param {string} version @param {string} recordRoot @param {string} root
 * @returns {string}
 */
export const auditStart = (bin, o, version, recordRoot, root) =>
  `${bin} audit start${flag('--cwd', o.repo)}${o.paths.map(p => ` --path=${shq(p)}`).join('')}${flag('--batch-bytes', o.batchBytes)}${flag('--lens-agents', o.lensAgents)}${o.gate ? flag('--gate-budget', String(GATE_BUDGET_S)) : ' --no-gate'}${o.dimensions ? '' : ' --no-dimensions'}${memoryFlags(o)}${flag('--craft-root', root)} --record ${shq(version)}${flag('--record-root', recordRoot)}`

/** The review's recall flags and a JSON file carrying the launcher's records. @param {AuditOptions} o */
const memoryFlags = o =>
  `${launchFlags({ ...o, optional: '', via: '' })}${o.priorDecisions ? ` --prior-decisions <(printf '%s' ${shq(o.priorDecisions)})` : ''}`
