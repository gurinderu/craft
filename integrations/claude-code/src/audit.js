import { runCliAudit } from '../../shared/cli-audit-steps.mjs'
import { runBudget } from '../../shared/run-budget.mjs'

export const meta = {
  name: 'audit',
  description: 'Audit a whole project as it stands, in any language: the craft binary runs the gate, lenses over the tracked files and the dimensions, and writes one report with a verdict.',
  whenToUse: 'A whole project rather than a diff: before a release, on taking over a repository, or for code no review read. Args, all optional: path, batchBytes, lensAgents, gate=false, dimensions=false, repo, priorDecisions; run=<absolute run dir> alone goes on. Each, and reading the `## Audit` answer: the craft:audit skill. Posts nothing; findings go to craft:addressing-findings. Once a workflow run has ended (completed, failed or stopped — not while you may still resume it), fold its real cost into the records it filed: `sh "<craft plugin root>/integrations/shared/craft-cli.sh" runs enrich-cost --run-id <wf_…>` (the plugin root is two directories above a craft skill\'s base directory), with the run id the Workflow completion names. Best-effort: if it fails, say so in one line and go on.',
  phases: [
    { title: 'Memory', detail: 'one recall of project decisions beside the first lenses, merged with priorDecisions=[records]; _recalled=true skips recall, and _recallDegraded=<one line> beside it preserves a launcher recall failure. After verification, the review\'s decision and project-rule judges sift findings; report and record retain applied decisions, deferrals, rules and degraded memory. A resume keeps the one recall and pending judge handoffs.' },
    { title: 'Start', detail: 'without craftBin, a service agent gets the released binary of this version (sh integrations/shared/craft-cli.sh --ensure --print-path, no Node needed); a service agent runs `craft audit start`, which scouts the tracked files, runs the mechanical gate over them and returns the lens agents of the first pass — none over a red gate', model: 'haiku' },
    { title: 'Agents', detail: 'the step\'s tasks — the lens agents over their batches of whole files, then the verifiers of Medium and above — run in parallel on the model and agent the binary named, each reading its prompt file and writing its answer file in the run directory' },
    { title: 'Submit', detail: 'a service agent runs `craft audit submit`, which reads the answer files and, when the pass ends, writes the report and files its record itself', model: 'haiku' },
    { title: 'Record', detail: 'only for a run the binary never finished or an argument its start refused: an INCOMPLETE record the binary files itself (`craft audit unfinished`)', model: 'haiku' },
  ],
}

export async function __run() {
// The craft release this engine shipped in, held to the plugin manifest by `cargo xtask check-workflows`.
const CRAFT_VERSION = '0.65.1' // x-release-please-version
return await runCliAudit({ args, agent, parallel, phase, log, budget: runBudget(budget, log) }, CRAFT_VERSION)
}
