// The start of the audit on the CLI's step protocol (realm @nick/craft, nodes #588, #759), as shell text for the service
// agent's Bash: `craft audit start`, which takes the engine's arguments on its stdin and judges them itself
// (integrations/shared/cli-step-args.mjs; #562), and runs the mechanical gate before any lens; the submit and status
// every kind shares (integrations/shared/cli-step-commands.mjs).
import { shq } from './plugin-script.mjs'
import { flag } from './cli-step-commands.mjs'

/** The longest one foreground Bash call may run: Claude Code's Bash tool takes `timeout` up to 600000 ms there. */
const START_TIMEOUT_MS = 600000
/**
 * The gate's budget the start is given, in seconds, so the gate and the listing of the files fit in that one call: the
 * binary's own default (900 s, for `craft audit run`, which no Bash call bounds) does not. A start whose arguments ask
 * for no gate runs none.
 */
const GATE_BUDGET_S = 540

/** How the service agent runs the start, which lists and sizes the repository's tracked files and runs the mechanical gate. */
export const auditStartTimeout = `in one Bash call with a timeout of ${START_TIMEOUT_MS} ms (it lists and sizes the repository's tracked files, and may build and lint the project for the mechanical gate, up to ${GATE_BUDGET_S} s)`

/**
 * The start, the engine's arguments aside: the mechanical gate within what the one Bash call leaves it
 * (`--gate-budget`), the prompts naming the skills under the plugin root `root` (`--craft-root`; a fetched binary finds
 * none above itself, and its lens and verifier prompts would then name no skill file), the run filed under `version`
 * (`--record`) through the plugin root `recordRoot` when one is known.
 * @param {string} bin @param {string} version @param {string} recordRoot @param {string} root @returns {string}
 */
export const auditStart = (bin, version, recordRoot, root) =>
  `${bin} audit start${flag('--gate-budget', String(GATE_BUDGET_S))}${flag('--craft-root', root)} --record ${shq(version)}${flag('--record-root', recordRoot)}`
