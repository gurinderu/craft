// craft's pi extension (the package's `pi.extensions`): the `craft_review`, `craft_triage` and `craft_audit` tools,
// craft's review, triage of findings and audit by the craft binary with its pi backend (realm @nick/craft, nodes #499,
// #504, #616, #850), each a run of integrations/pi/run-tool.mjs. The review takes its flags as one string; the triage and
// the audit take named arguments, each the binary's flag of its name, as OpenCode's tools do
// (integrations/shared/craft-run-flags.mjs), with pi's own `thinking` beside them.
import { flagWords } from '../shared/craft-run.mjs'
import { AUDIT_ARGS, TRIAGE_ARGS, runFlags } from '../shared/craft-run-flags.mjs'
import { runTool } from './run-tool.mjs'

/** @typedef {import('./run-tool.mjs').ToolDefinition} ToolDefinition */
/** @typedef {import('./run-tool.mjs').Params} Params */
/** @typedef {{ registerTool(tool: ToolDefinition): void }} ExtensionAPI */

const REVIEW =
  "craft's review of the current change (the mechanical gate, review lenses per language profile, verification, one report and an Approve/Warning/Block verdict), each review agent its own `pi -p` process; it runs long. `args`: the review's flags as one string, for example `--base main --depth light`, `--base <commit> --delta --full-every 0` (re-review of fix commits, chained to the branch's last round), `--run <dir>` (resume), `--models <model>`, `--thinking <level>`, `--no-gate`, `--pr <n> --comment`."

const TRIAGE =
  "craft's triage of review findings by the craft binary (`craft triage run --backend pi`): gathers the findings, sifts out what project memory settled, validates each against the code, and writes one ordered fix plan with its ledger (no edits), each task its own `pi -p` process; it runs long. It answers with the plan file (`plan.json`: `plan_markdown`, `ledger`, `issues`) to read, or what stopped the run and how to resume it: this tool called again with `run` and the arguments the answer names beside it. Arguments, each the binary's flag of that name: `report` and/or `pr` — at least one; the rest optional. Memory: the run's agents cannot reach an MCP store, so always recall first in this session, write the records (possibly `[]`, in the `priorDecisions` shape) to a JSON file and pass `prior-decisions` with `recall` \"false\", and `recall-degraded` if that recall failed or was cut short. On a resume (`run`) pass no memory arguments."

const AUDIT =
  "craft's audit of a whole project by the craft binary (`craft audit run --backend pi`): every git-tracked file as it stands, not a diff, each to its language profile, in batches of whole files; every Medium-and-above finding verified; beside the lenses, one agent per dimension over the whole scope; one report with a verdict; it posts nothing. Each task is its own `pi -p` process; it runs long. It answers with the verdict and the report's path, what it left unread or unjudged (INCOMPLETE until a resume reads it), or what stopped it and how to go on: this tool called again with `run` and the arguments the answer names beside it. Arguments, each the binary's flag of that name, all optional. Memory: the run's agents cannot reach an MCP store, so always recall first in this session, write the records (possibly `[]`, in the `priorDecisions` shape) to a JSON file and pass `prior-decisions` with `recall` \"false\", and `recall-degraded` if that recall failed or was cut short. On a resume (`run`) pass no memory arguments."

const MODELS = "The pi model for every tier, or `opus=<model>,sonnet=<model>,haiku=<model>`; default pi's own configured model."
const THINKING =
  "pi's thinking level (off, minimal, low, medium, high, xhigh, max) for every tier, or `opus=<level>,sonnet=<level>,haiku=<level>`; default opus high, sonnet medium, haiku low."
const RUN =
  "A run directory, to resume the run or go on with it, with the arguments the answer's resume names beside it (the `models`, `thinking` and `concurrency` it started with: the run does not read them back)."
const CONCURRENCY = 'Agents at once, 1 to 16 (default 4).'
const PRIORS = 'A JSON file (never `-`) of the records recalled, a list in the priorDecisions shape.'

/** What each named argument is. @type {Record<string, string>} */
const ARGUMENTS = {
  report: 'A findings report file; write pasted findings to a file first.',
  pr: 'A pull request number: its review threads.',
  base: "The reviewed head's SHA.",
  'pr-base': "The PR's merge-base with trunk, only beside `base`.",
  repo: 'An absolute path, when the findings are in another repository.',
  'prior-ledger': 'A JSON file (never `-`) of a prior ledger.',
  'prior-decisions': PRIORS,
  path: 'Paths from the repository root, space-separated, quoted when holding a space; absent, the whole project.',
  'batch-bytes': 'The bytes of whole files one lens agent reads at most (default 150000).',
  'lens-agents': 'The lens agents one pass buys at most; the rest stays unread for a resume.',
  cwd: 'A directory inside the repository to audit.',
  dimensions: '"false" runs none of the agents that judge the whole scope at once; a dimension that did not run leaves the audit INCOMPLETE at Warning.',
  recall:
    '"false" recalls nothing: only `prior-decisions` apply; always "false" on a new run, beside the records this session recalled; never on a resume (`run`).',
  'recall-degraded': 'Why the recall behind `prior-decisions` failed or was cut short, in a few words; only beside `recall` "false".',
  run: RUN,
  models: MODELS,
  concurrency: CONCURRENCY,
  thinking: THINKING,
}

/** pi's own flag beside the binary's flags of every kind. */
const PI_ONLY = ['thinking']

/** A JSON schema of named string arguments, none required, no other. @param {readonly string[]} names */
const named = names => ({
  type: 'object',
  properties: Object.fromEntries(names.map(n => [n, { type: 'string', description: ARGUMENTS[n] }])),
  additionalProperties: false,
})

/** The review's `args` as its flags; any other parameter refused. @param {Params} params */
function reviewFlags({ args, ...rest }) {
  const other = Object.keys(rest).filter(k => rest[k] !== undefined)
  if (other.length) return { refused: `${other.map(k => `\`${k}\``).join(', ')} refused: the review takes its flags in \`args\` alone. Nothing ran.` }
  if (args !== undefined && typeof args !== 'string') return { refused: '`args` refused: not one string of flags. Nothing ran.' }
  return { flags: flagWords(args ?? '') }
}

/** @param {ExtensionAPI} pi */
export default function craftTools(pi) {
  pi.registerTool(
    runTool({
      name: 'craft_review',
      label: 'craft review',
      description: REVIEW,
      promptSnippet: "Run craft's review of the current change and report its verdict",
      parameters: {
        type: 'object',
        properties: { args: { type: 'string', description: "The review's flags, as on the `craft review run` command line; none for the defaults." } },
        additionalProperties: false,
      },
      kind: 'review',
      flags: reviewFlags,
    }),
  )
  pi.registerTool(
    runTool({
      name: 'craft_triage',
      label: 'craft triage',
      description: TRIAGE,
      promptSnippet: "Run craft's triage of review findings into one fix plan",
      parameters: named([...TRIAGE_ARGS, ...PI_ONLY]),
      kind: 'triage',
      flags: params => runFlags('triage', params, PI_ONLY),
    }),
  )
  pi.registerTool(
    runTool({
      name: 'craft_audit',
      label: 'craft audit',
      description: AUDIT,
      promptSnippet: "Run craft's audit of the whole project as it stands and report its verdict",
      parameters: named([...AUDIT_ARGS, ...PI_ONLY]),
      kind: 'audit',
      flags: params => runFlags('audit', params, PI_ONLY),
    }),
  )
}
