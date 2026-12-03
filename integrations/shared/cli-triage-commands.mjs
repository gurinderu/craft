// The start of the triage on the CLI's step protocol (realm @nick/craft, node #616), as shell text for the service
// agent's Bash: `craft triage start`, which takes the engine's arguments on its stdin and judges them itself
// (integrations/shared/cli-step-args.mjs; #562); the submit and status every kind shares
// (integrations/shared/cli-step-commands.mjs).
import { shq } from './plugin-script.mjs'
import { flag } from './cli-step-commands.mjs'

// A start reads the report and asks gh for the PR's threads; past a Bash call's default two minutes, so five.
export const triageStartTimeout = "in one Bash call with a timeout of 300000 ms (it may read the PR's review threads through gh)"

/**
 * The start, the engine's arguments aside: the run filed under `version` (`--record`) through the plugin root
 * `recordRoot` when one is known.
 * @param {string} bin @param {string} version @param {string} recordRoot @returns {string}
 */
export const triageStart = (bin, version, recordRoot) => `${bin} triage start --record ${shq(version)}${flag('--record-root', recordRoot)}`
