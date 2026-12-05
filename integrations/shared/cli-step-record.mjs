// The run records a driver of the CLI's step protocol has filed (integrations/shared/cli-step-driver.mjs; realm
// @nick/craft, nodes #616, #588, #551): only for a run the craft binary never finished — a start or resume that did
// not go through, a step lost with no status to read, the round backstop — and the engine's arguments the binary
// refused (realm @nick/craft, node #562). A run the binary finished files its own record (`craft <kind> start
// --record`), and one it stopped on the usage limit files it when the resumed run finishes, so it is never filed twice.
// Each is filed by the binary itself (`craft <kind> unfinished`, integrations/shared/cli-step-unfinished.mjs); a
// refusal apart from any run, so a refused resume never files into the run it named. A write that did not land is said
// in the answer.
import { telemetryLossNoter, telemetryLostSection } from './review-coverage.mjs'
import { NO_BINARY, fileUnfinished, filedBy } from './cli-step-unfinished.mjs'

/** @typedef {import('./cli-review-stop.mjs').Why} Why @typedef {import('./cli-step-service.mjs').Serve} Serve */
/** @typedef {{ log: (message: string) => void, budget?: { spent: () => number | null } }} Filer */
/** @typedef {{ bin: string, run: string, repo: string, root: string }} Where  the binary ('' never got), the run's directory ('' none known), its repository and plugin root ('' none) */

/** The answer to a refused argument, as every engine's refusal has said it. @param {string} why @returns {string} */
export const refusalReport = why => [`## Verdict`, `⚠️ INCOMPLETE — ${why}`].join('\n')

/**
 * The recorder of one run of the kind `kind`, filed through `serve` where `at()` says, and the section the answer
 * carries for any write that did not land.
 * @param {Filer} sb @param {string} kind @param {string} craftVersion @param {Serve | null} serve
 * @param {() => Where} at
 */
export function stepRecorder(sb, kind, craftVersion, serve, at) {
  /** @type {string[]} */
  const lost = []
  /** @type {string[]} */
  const said = []
  const noteLoss = telemetryLossNoter(lost, sb.log)
  const tokens = () => sb.budget?.spent() ?? null
  /** @param {Why | { refused: string }} why */
  async function file(why) {
    // Filed already by the binary's recovery of a lost step: what it said is noted.
    if ('filed' in why) {
      filedBy(noteLoss, why.filed)
      return
    }
    const { bin, repo, root, run: known } = at()
    const runDir = 'refused' in why ? '' : known
    if (!bin || !serve) {
      said.push(NO_BINARY)
      return
    }
    await fileUnfinished(serve, noteLoss, bin, kind, { run: runDir, repo, version: craftVersion, root, via: '', tokens: tokens(), ...why })
  }
  return {
    /**
     * What the binary refused, the first one's class in `notRun`, and the refusal's report.
     * @param {Array<[string, string]>} refused
     */
    refusal: async refused => {
      const cls = refused[0]?.[1]
      if (cls) await file({ refused: cls })
      return refusalReport(refused.map(([why]) => why).join(' '))
    },
    /** A run the binary never finished, INCOMPLETE with its cause's lines in `notRun`. @param {Why} why */
    unfinished: why => file(why),
    /** What was said of the records, and the section naming each write that did not land; '' when all did. */
    notes: () => [...said, telemetryLostSection(lost).trim()].filter(Boolean).join('\n\n'),
  }
}
