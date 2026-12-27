// The tools craft registers in OpenCode, once for both runtimes: host-v1.ts turns each into a `tool()`,
// host-v2.ts into a `ctx.tool` definition with a JSON Schema input.
import type { Host, ToolAnswer, ToolCall, ToolSpec } from './host.ts'
import { spawn } from 'node:child_process'
import path from 'node:path'
import { AUDIT_ARGS, runAudit } from './audit.ts'
import { runOnBinary } from './binary-run.ts'
import { controlRuns } from './run-control.ts'
import { runTriageFindings, TRIAGE_ARGS } from './triage-findings.ts'

// The review, the triage and the audit are the craft binary's own drivers with its opencode backend (binary-run.ts);
// the review first checks the repository's review profile (`craft init --propose`).
function stopPreflight(pid: number | undefined) {
  if (!pid || process.platform === 'win32') return
  try {
    process.kill(-pid, 'SIGTERM')
  } catch {
    // The process may already have exited.
  }
}

async function profilePreflight(wrapper: string, cwd: string, signal?: AbortSignal): Promise<string | undefined> {
  const child = spawn('sh', [wrapper, 'init', '--propose', '--cwd', cwd], { cwd, detached: process.platform !== 'win32', ...(signal ? { signal } : {}) })
  const stop = () => {
    stopPreflight(child.pid)
    child.kill()
  }
  signal?.addEventListener('abort', stop, { once: true })
  const timer = setTimeout(stop, 120_000)
  try {
    let stdout = ''
    let stderr = ''
    child.stdout.setEncoding('utf8').on('data', (chunk: string) => {
      stdout += chunk
    })
    child.stderr.setEncoding('utf8').on('data', (chunk: string) => {
      stderr += chunk
    })
    await new Promise<void>((resolve, reject) => {
      child.on('error', reject)
      child.on('close', code => (code === 0 ? resolve() : reject(new Error(`init exited ${String(code)}: ${stderr}`))))
    })
    const result: unknown = JSON.parse(stdout)
    if (!result || typeof result !== 'object' || !('exists' in result) || typeof result.exists !== 'boolean') {
      return 'The review profile could not be checked: craft init returned an invalid response. Nothing ran.'
    }
    return result.exists
      ? undefined
      : `No review profile exists for ${cwd}. Ask the user whether to set it up with the review-init skill for that repository or continue without it. To continue without setup, call review again with --without-profile. Nothing ran.`
  } catch (error) {
    return `The review profile could not be checked: ${String(error)}. Nothing ran.`
  } finally {
    clearTimeout(timer)
    signal?.removeEventListener('abort', stop)
  }
}

function profileOptions(words: string[], directory: string) {
  const skip = words.includes('--without-profile')
  const forwarded = words.filter(w => w !== '--without-profile')
  const resumed = forwarded.some(w => w === '--run' || w.startsWith('--run='))
  const cwdIndex = forwarded.indexOf('--cwd')
  const requestedCwd = cwdIndex >= 0 ? forwarded[cwdIndex + 1] : forwarded.find(w => w.startsWith('--cwd='))?.slice(6)
  return { forwarded, skip, resumed, cwd: path.resolve(directory, requestedCwd ?? '.') }
}

// As before the triage and the audit shared it: the agents first, then integrations/shared/ loaded, the flags read
// and the profile checked.
function runReview(host: Host, args: string, call: ToolCall): Promise<ToolAnswer> {
  return runOnBinary(host, 'review', call, async ({ flagWords, WRAPPER }) => {
    const { forwarded, skip, resumed, cwd } = profileOptions(flagWords(args), host.directory)
    const ends = [call.signal, call.stop].filter(s => s !== undefined)
    const why = skip || resumed ? undefined : await profilePreflight(WRAPPER, cwd, AbortSignal.any(ends))
    return why ? { answer: { title: 'craft review: profile', output: why } } : { flags: forwarded }
  })
}

/** What a tool on the binary answers when craft's agents, commands and skills could not be registered (plugin-content.ts). */
export function unregisteredAnswer(reason: string, name = 'review'): string {
  return `⚠️ INCOMPLETE — craft could not register its agents, commands and skills on this OpenCode: ${reason}. The ${name === 'review' ? 'review' : `\`${name}\` tool`} runs every task on craft's \`review-task\` agent, which is not there. Nothing ran.`
}

/**
 * The tools when the registration failed: each says why in its description and answer instead of running into the
 * binary's "not installed" refusal, which would send the user to reinstall a package that is installed.
 */
export const withoutContent = (tools: readonly ToolSpec[], reason: string): ToolSpec[] =>
  tools.map(spec => ({
    ...spec,
    description: `Not available here: craft could not register its agents, commands and skills on this OpenCode (${reason}); a call answers INCOMPLETE and runs nothing.`,
    run: () => Promise.resolve(unregisteredAnswer(reason, spec.name)),
  }))

/** Each named argument optional: the binary refuses a call that names no source, or a source beside `run`. */
const optional = (names: readonly string[]) => Object.fromEntries(names.map(n => [n, { optional: true }]))

/** The state and the stop of the runs going in this server: 2.x's alone, where a run outlives its call (background.ts). */
export const RUN_CONTROL: ToolSpec = {
  name: 'craft-run',
  description:
    'The craft runs (`review`, `audit`, `triage-findings`) going in this OpenCode server: `action` "status" gives each run\'s latest progress, how long it has gone and its run directory (`id`: that run alone); `action` "stop" stops one — its `id`, or none when this session has a single run going. Use it only when the user asks how a run is doing or to stop it, never to wait for one: a run\'s answer arrives by itself as a message.',
  args: {
    action: { optional: false, description: '`status` or `stop`' },
    id: { optional: true, description: "the run's id, as the tool that started it said" },
  },
  run: (_host, { action, id }, call) => Promise.resolve(controlRuns(action, id, call.sessionID)),
}

export const TOOLS: readonly ToolSpec[] = [
  {
    name: 'triage-findings',
    description:
      "craft's triage of review findings by the `craft` binary (`craft triage run --backend opencode`): gathers the findings, sifts out what project memory settled, validates each against the code, and writes one ordered fix plan with its ledger (no edits); each task runs as a child session of this session on craft's read-only agents, on this session's model. It runs long, so where this OpenCode can take a late answer the call returns once the run has started, saying so and naming the run; that is not the answer, which arrives by itself later as a message headed `<background-result kind=\"craft-triage-findings\" …>`. Until then do not poll, start it again or say what it found; tell the user it runs, and leave the files under review as they are. Elsewhere the call returns the answer itself. It answers with the plan file (`plan.json`: `plan_markdown`, `ledger`, `issues`) to read, or what stopped the run and how to resume it: this tool called again with `run` alone. Arguments, each the binary's flag of that name: `report` (a findings report file; write pasted findings to a file first) and/or `pr` (a PR number, its review threads) — at least one; `base` (the reviewed head's SHA), `pr-base` (the PR's merge-base with trunk, only beside `base`), `repo` (an absolute path when the findings are in another repository), `prior-ledger` and `prior-decisions` (JSON files, never `-`; `prior-decisions` a list of records in the priorDecisions shape), `run` (a run directory, alone, to resume), `models`, `concurrency`. Memory: an MCP store the project pins (`CRAFT_MEMORY` or the `craft-memory:` line) the run recalls itself, on craft's `memory-recall` agent, which is offered this session's memory-store tools whose names read (search, look, list, get, read, recall); a backend that is not MCP (harness, repo files or none) it recalls for itself as before: in both cases pass no memory arguments. An MCP store found by capability and not pinned is out of the run's own agents' reach: recall with the `memory` skill and pass what you recalled (possibly an empty list, in the `priorDecisions` shape) as `prior-decisions` with `recall` \"false\". Pass `prior-decisions` (a JSON file, never `-`: a list of records in the `priorDecisions` shape) only to add records the store may not hold yet, such as rejections just read from a PR thread; `recall` \"false\" beside it only when you already recalled in this session, and `recall-degraded` (why, in a few words) when that recall failed or was cut short. Where this OpenCode lacks the `memory-recall` agent and the project pins an MCP store (`CRAFT_MEMORY` or the `craft-memory:` line), the run refuses to start unless given `prior-decisions` or `recall` \"false\". On a resume (`run`) pass no memory arguments.",
    args: optional(TRIAGE_ARGS),
    run: (host, args, call) => runTriageFindings(host, args, call),
  },
  {
    name: 'audit',
    description:
      'craft\'s audit of a whole project by the `craft` binary (`craft audit run --backend opencode`): every git-tracked file as it stands, not a diff, each to its language profile, in batches of whole files; every Medium-and-above finding verified; beside the lenses, one agent per dimension over the whole scope; one report with a verdict; it posts nothing. As in the review, each task runs as a child session of this session on craft\'s read-only agents, on this session\'s model. It runs long, so where this OpenCode can take a late answer the call returns once the run has started, saying so and naming the run; that is not the answer, which arrives by itself later as a message headed `<background-result kind="craft-audit" …>`. Until then do not poll, start it again or say what it found; tell the user it runs, and leave the files under review as they are. Elsewhere the call returns the answer itself. It answers with the verdict and the report\'s path, what it left unread or unjudged (INCOMPLETE until a resume reads it), or what stopped it and how to go on: this tool called again with `run` alone. Arguments, each the binary\'s flag of that name, all optional: `path` (paths from the repository root, space-separated, quoted when holding a space; absent, the whole project), `batch-bytes`, `lens-agents` (the lens agents one pass buys at most), `cwd` (a directory inside the repository to audit), `run` (a run directory, alone, to go on with it), `models`, `concurrency`, `dimensions` ("false" runs none of the agents that judge the whole scope at once — architecture, dead code, duplication, test health and, with Rust, its security, Miri, semver, build-matrix, dependency, unused-crate, crate-decomposition, test-coverage and inter-crate contract checks; a dimension that did not run leaves the audit INCOMPLETE at Warning until a resume runs it). Memory: an MCP store the project pins (`CRAFT_MEMORY` or the `craft-memory:` line) the run recalls itself, on craft\'s `memory-recall` agent, which is offered this session\'s memory-store tools whose names read (search, look, list, get, read, recall); a backend that is not MCP (harness, repo files or none) it recalls for itself as before: in both cases pass no memory arguments. An MCP store found by capability and not pinned is out of the run\'s own agents\' reach: recall with the `memory` skill and pass what you recalled (possibly an empty list, in the `priorDecisions` shape) as `prior-decisions` with `recall` "false". Pass `prior-decisions` (a JSON file, never `-`: a list of records in the `priorDecisions` shape) only to add records the store may not hold yet, such as rejections just read from a PR thread; `recall` "false" beside it only when you already recalled in this session, and `recall-degraded` (why, in a few words) when that recall failed or was cut short. Where this OpenCode lacks the `memory-recall` agent and the project pins an MCP store (`CRAFT_MEMORY` or the `craft-memory:` line), the run refuses to start unless given `prior-decisions` or `recall` "false". On a resume (`run`) pass no memory arguments.',
    args: optional(AUDIT_ARGS),
    run: (host, args, call) => runAudit(host, args, call),
  },
  {
    name: 'review',
    description:
      "craft's review of the current change by the `craft` binary (`craft review run --backend opencode`): the mechanical gate, review lenses per language profile, verification, one report and the `## Verdict` block; each task runs as a child session of this session on craft's read-only agents, on this session's model. It runs long, so where this OpenCode can take a late answer the call returns once the run has started, saying so and naming the run; that is not the answer, which arrives by itself later as a message headed `<background-result kind=\"craft-review\" …>`. Until then do not poll, start it again or say what it found; tell the user it runs, and leave the files under review as they are. Elsewhere the call returns the answer itself. When the profile is missing, ask the user to set it up with review-init or continue without it; pass --without-profile only on their choice. Memory: an MCP store the project pins (`CRAFT_MEMORY` or the `craft-memory:` line) the run recalls itself, on craft's `memory-recall` agent, which is offered this session's memory-store tools whose names read (search, look, list, get, read, recall); a backend that is not MCP (harness, repo files or none) it recalls for itself as before: in both cases pass no memory flags. An MCP store found by capability and not pinned is out of the run's own agents' reach: recall with the `memory` skill and pass what you recalled (possibly an empty list, in the `priorDecisions` shape) with `--no-recall --prior-decisions <file>`. Pass `--prior-decisions <file>` (a JSON list of records in the `priorDecisions` shape) only to add records the store may not hold yet, such as rejections just read from a PR thread; `--no-recall` beside it only when you already recalled in this session, and `--recall-degraded=<why>`, quoted as one word, e.g. `'--recall-degraded=iskron_search refused'`, when that recall failed or was cut short. Where this OpenCode lacks the `memory-recall` agent and the project pins an MCP store (`CRAFT_MEMORY` or the `craft-memory:` line), the run refuses to start unless given `--prior-decisions <file>` or `--no-recall`. On a resume (`--run <dir>`) pass no memory flags. Arg `args` takes the review's flags as one string (for example `--base main`, `--depth light`, `--pr 123 --comment`, `--run <dir>` to resume — the answer names it so —, `--models <provider/model>`), or none.",
    args: { args: { optional: true } },
    run: (host, args, call) => runReview(host, args['args'] ?? '', call),
  },
]
