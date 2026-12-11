import { runCliTriage } from '../../shared/cli-triage-steps.mjs'
import { runBudget } from '../../shared/run-budget.mjs'

export const meta = {
  name: 'triage-findings',
  description: 'Triage review findings from a report or a PR\'s comments into one validated, ordered fix plan, with the project\'s memory applied; it edits nothing.',
  whenToUse: 'Any batch of review findings, before fixing them. Args: report=<path> and/or pr=<number>; base=<the reviewed head>; prBase=<the PR\'s fork point>; priorDecisions; priorLedger=<prior {stable_id, verdict, reason}>; repo=<absolute path>; run=<run directory> alone resumes. How to set each: the craft:addressing-findings skill. Returns a `## Triage` block naming the plan.json to read. Once a workflow run has ended (completed, failed or stopped — not while you may still resume it), fold its real cost into the records it filed: `sh "<craft plugin root>/integrations/shared/craft-cli.sh" runs enrich-cost --run-id <wf_…>` (the plugin root is two directories above a craft skill\'s base directory), with the run id the Workflow completion names. Best-effort: if it fails, say so in one line and go on.',
  phases: [
    { title: 'Start', detail: 'without craftBin, a service agent gets the released binary of this version (sh integrations/shared/craft-cli.sh --ensure --print-path, no Node needed); a service agent runs `craft triage start` and returns the first tasks', model: 'haiku' },
    { title: 'Agents', detail: 'the step\'s tasks — gatherers, the memory\'s recall and judges, validators, the plan — run in parallel on the model the binary named, each reading its prompt file and writing its answer file in the run directory' },
    { title: 'Submit', detail: 'a service agent runs `craft triage submit`, which reads the answer files and, when the run ends, files its record itself', model: 'haiku' },
    { title: 'Record', detail: 'only for a run the binary never finished or an argument its start refused: an INCOMPLETE record the binary files itself (`craft triage unfinished`)', model: 'haiku' },
  ],
}

export async function __run() {
// The craft release this engine shipped in, held to the plugin manifest by `cargo xtask check-workflows`.
const CRAFT_VERSION = '0.65.1' // x-release-please-version
return await runCliTriage({ args, agent, parallel, phase, log, budget: runBudget(budget, log) }, CRAFT_VERSION)
}
