import { runCliReview } from '../../shared/cli-review-steps.mjs'
import { runBudget } from '../../shared/run-budget.mjs'

export const meta = {
  name: 'review',
  description: 'Review a diff in any language: the craft binary runs the gate, the language lenses and verification, and writes one report with a verdict.',
  whenToUse: 'A diff or PR before commit or merge. Args (optional): repo=<absolute path>; base=<ref>; depth=light|full; fresh=true; delta=true (only the fix commits since base, an earlier review\'s commit); gate=false for untrusted code (the gate runs it); comment=true; run=<absolute run dir> alone resumes. Every argument: the craft:craft skill. Returns a `## Verdict` block naming the report. Once a workflow run has ended (completed, failed or stopped — not while you may still resume it), fold its real cost into the records it filed: `sh "<craft plugin root>/integrations/shared/craft-cli.sh" runs enrich-cost --run-id <wf_…>` (the plugin root is two directories above a craft skill\'s base directory), with the run id the Workflow completion names. Best-effort: if it fails, say so in one line and go on.',
  phases: [
    { title: 'Start', detail: 'without craftBin, a service agent gets the released binary of this version (sh integrations/shared/craft-cli.sh --ensure --print-path, no Node needed); with craftBin and no craftRoot, one locates the plugin root the run is filed through; a service agent runs `craft review start` and returns the first tasks', model: 'haiku' },
    { title: 'Agents', detail: 'the step\'s tasks run in parallel on the model the binary named, each reading its prompt file and writing its answer file in the run directory' },
    { title: 'Submit', detail: 'a service agent runs `craft review submit`, which reads the answer files and files the run\'s telemetry itself: a checkpoint as a phase ends, the record when the run finishes', model: 'haiku' },
    { title: 'Record', detail: 'only for a run the binary never finished (its step unreadable, the round backstop, a resume refused) or an argument its start refused: an INCOMPLETE record the binary files itself (`craft review unfinished`), into the run\'s checkpoints when it has a run directory', model: 'haiku' },
  ],
}

export async function __run() {
// The craft release this engine shipped in, held to the plugin manifest by `cargo xtask check-workflows`.
const CRAFT_VERSION = '0.65.1' // x-release-please-version
return await runCliReview({ args, agent, parallel, phase, log, budget: runBudget(budget, log) }, CRAFT_VERSION)
}
