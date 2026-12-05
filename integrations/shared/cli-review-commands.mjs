// The `craft review` command lines of the CLI's step protocol (realm @nick/craft, node #453), as shell text: the
// Claude Code driver hands them to a service agent inside its prompts (integrations/shared/cli-review-steps.mjs; the other hosts run
// the binary's own driver, realm @nick/craft, node #499). Each flag only when it differs from the binary's default.
import { shq } from './plugin-script.mjs'
import { stepCommands } from './cli-step-commands.mjs'
import { TURN_DELTA } from './run-record.mjs'

/** @typedef {{ bin: string, root: string, recordRoot?: string }} Where  the binary as a shell word; the plugin root its prompts name ('' to let it look above itself); the root the run is filed through when only that was located */

// The scout, a re-review's red team, up to three lens rounds, unit mode's coordinator (the Seam phase), the dedup,
// verification in up to two waves (a split deciding pair buys the rest of its panel), the completeness critic, the
// lenses it admits with their dedup and verification in up to two waves, the memory's match judge and its rule judge —
// sixteen steps, each asked at most three times (the binary's two retries): forty-eight rounds; three spare. Only a
// backstop: the binary decides when the run is done.
export const MAX_ROUNDS = 51

// Each command whose step can be large prints it in pages (integrations/shared/cli-review-paged.mjs; realm @nick/craft,
// node #625); a brief recovery is bounded, and prints whole.
const PAGED = ' --paged'

/**
 * `craft review start`, the engine's arguments aside: the binary takes the review's options from them on its stdin
 * (integrations/shared/cli-step-args.mjs; realm @nick/craft, node #562). The binary stores the root in the run's
 * state, so submit renders its retries and verifiers with the same one, and finds the run-record adapter in it.
 * `--record` has the binary file the run's telemetry itself under the driver's version, `--record-root` the plugin root
 * it is filed through when that is not the one the prompts name.
 * @param {Where} where @param {string} version  the driver's craft version @returns {string}
 */
export const startCommand = ({ bin, root, recordRoot }, version) =>
  `${bin} review start${root ? ` --craft-root ${shq(root)}` : ''}${recordRoot ? ` --record-root ${shq(recordRoot)}` : ''} --record ${shq(version)}${PAGED}`

// `craft review submit` and `craft review recover`, as every kind spells them (integrations/shared/cli-step-commands.mjs).
const reviewSteps = stepCommands('review')
/**
 * The review's submit, with its telemetry and record root after the shared task flags.
 * @param {string} bin @param {string} run
 * @param {import('./cli-step-commands.mjs').Said & { recordRoot?: string }} said
 * @param {{ agents: number, tokens: number | null }} spent
 */
export const submitCommand = (bin, run, said, { agents, tokens }) =>
  `${reviewSteps.submit(bin, run, said)}${said.recordRoot ? ` --record-root ${shq(said.recordRoot)}` : ''} --agents ${agents}${tokens === null ? '' : ` --output-tokens ${tokens} --output-tokens-scope ${TURN_DELTA}`}${PAGED}`
/**
 * `craft review recover` (realm @nick/craft, node #731): what the driver saw of the lost step, the telemetry a re-file
 * of the run's record carries, and whether only the brief status is read (#522) — else its ending is paged.
 * @param {string} bin @param {string} run @param {import('./cli-review-stop.mjs').Seen} seen
 * @param {{ agents: number, tokens: number | null }} spent @param {boolean} brief @returns {string}
 */
export const recoverCommand = (bin, run, seen, { agents, tokens }, brief) =>
  `${reviewSteps.recover(bin, run, seen, {})} --agents ${agents}${tokens === null ? '' : ` --output-tokens ${tokens} --output-tokens-scope ${TURN_DELTA}`}${brief ? ' --brief' : PAGED}`

/**
 * `craft review comment` over the run, the engine's arguments aside — the pull request is the binary's to read from
 * them —, with the plugin root the record is amended through.
 * @param {Where} where @param {string} run @returns {string}
 */
export function commentCommand(where, run) {
  const recordRoot = where.recordRoot || where.root
  return `${where.bin} review comment --run ${shq(run)}${recordRoot ? ` --record-root ${shq(recordRoot)}` : ''}${PAGED}`
}
