// The tools craft registers in OpenCode, once for both runtimes: host-v1.ts turns each into a `tool()`,
// host-v2.ts into a `ctx.tool` definition with a JSON Schema input.
import type { Host, ToolAnswer, ToolCall, ToolSpec } from './host.ts'
import { spawn } from 'node:child_process'
import path from 'node:path'
import { AUDIT_ARGS, runAudit } from './audit.ts'
import { runOnBinary } from './binary-run.ts'
import { runRustAudit } from './rust-audit.ts'
import { runTriageFindings, TRIAGE_ARGS } from './triage-findings.ts'

// The host as a workflow sees it from inside one tool call: every child session it opens nests under the calling
// session (OpenCode's parentID, observed on 1.19.5 and 2.2.7); a call with no session leaves them top-level.
export function nestedUnder(host: Host, parent: string | undefined): Host {
  if (!parent) return host
  return { ...host, runChild: req => host.runChild({ ...req, parentID: parent }) }
}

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
    const why = skip || resumed ? undefined : await profilePreflight(WRAPPER, cwd, call.signal)
    return why ? { answer: { title: 'craft review: profile', output: why } } : { flags: forwarded }
  })
}

// The tools that run on the craft binary's driver, their tasks child sessions read by the reply reader fixed for #626
// (host-v2.ts), on both lines.
const ON_BINARY = new Set(['review', 'triage-findings', 'audit'])

// What the Rust audit answers on OpenCode 2.x, before any child session. Built here, without integrations/shared/, so a
// plugin copy without it still answers. It is the plugin's own fan-out (orchestrator.ts), whose child sessions never
// answered on 2.x; it goes with B7's last package (realm @nick/craft, nodes #562, #627).
export function refusalOnV2(name: string): string {
  return `⚠️ INCOMPLETE — craft's \`${name}\` is not yet enabled in OpenCode 2.x: its child sessions never answered in testing (craft 0.50.0, OpenCode 2.2.7), and it does not run on the child-session reader \`/craft-review\`, \`/audit\` and \`/triage-findings\` use. Until it is, use OpenCode 1.x, Claude Code, Codex or pi. Nothing ran.`
}

/**
 * The tools as the 2.x entry (`setup`) registers them: those on the binary as on 1.x; the Rust audit refuses up front
 * and says so in its description; all stay registered, to answer a call with why.
 */
export const onV2 = (tools: readonly ToolSpec[]): ToolSpec[] =>
  tools.map(spec =>
    ON_BINARY.has(spec.name)
      ? spec
      : {
          ...spec,
          description: `Not available on OpenCode 2.x yet: craft's \`${spec.name}\` answers INCOMPLETE and runs nothing (use OpenCode 1.x, Claude Code, Codex or pi).`,
          run: () => Promise.resolve(refusalOnV2(spec.name)),
        },
  )

/** What a tool on the binary answers when craft's agents, commands and skills could not be registered (plugin-content.ts). */
export function unregisteredAnswer(reason: string, name = 'review'): string {
  return `⚠️ INCOMPLETE — craft could not register its agents, commands and skills on this OpenCode: ${reason}. The ${name === 'review' ? 'review' : `\`${name}\` tool`} runs every task on craft's \`review-task\` agent, which is not there. Nothing ran.`
}

/**
 * The tools when the registration failed: each on the binary says why in its description and answer instead of running
 * into the binary's "not installed" refusal, which would send the user to reinstall a package that is installed.
 */
export const withoutContent = (tools: readonly ToolSpec[], reason: string): ToolSpec[] =>
  tools.map(spec =>
    ON_BINARY.has(spec.name)
      ? {
          ...spec,
          description: `Not available here: craft could not register its agents, commands and skills on this OpenCode (${reason}); a call answers INCOMPLETE and runs nothing.`,
          run: () => Promise.resolve(unregisteredAnswer(reason, spec.name)),
        }
      : spec,
  )

/** Each named argument optional: the binary refuses a call that names no source, or a source beside `run`. */
const optional = (names: readonly string[]) => Object.fromEntries(names.map(n => [n, { optional: true }]))

export const TOOLS: readonly ToolSpec[] = [
  {
    name: 'rust-audit',
    description:
      'Full Rust crate audit: fan out the craft review agents (reviewer, architecture, security, and Miri if unsafe is present) and synthesize one severity-ranked report. Optional arg `base` fixes the diff base ref.',
    args: { base: { optional: true } },
    run: (host, args, call) => runRustAudit(nestedUnder(host, call.sessionID), args['base'] === undefined ? {} : { base: args['base'] }),
  },
  {
    name: 'triage-findings',
    description:
      "craft's triage of review findings by the `craft` binary (`craft triage run --backend opencode`): gathers the findings, sifts out what project memory settled, validates each against the code, and writes one ordered fix plan with its ledger (no edits); each task runs as a child session of this session on craft's read-only agents, on this session's model. It answers with the plan file (`plan.json`: `plan_markdown`, `ledger`, `issues`) to read, or what stopped the run and how to resume it: this tool called again with `run` alone. Its agents cannot read an MCP store: recall first and pass the records as `prior-decisions`. Arguments, each the binary's flag of that name: `report` (a findings report file; write pasted findings to a file first) and/or `pr` (a PR number, its review threads) — at least one; `base` (the reviewed head's SHA), `pr-base` (the PR's merge-base with trunk, only beside `base`), `repo` (an absolute path when the findings are in another repository), `prior-ledger` and `prior-decisions` (JSON files, never `-`; `prior-decisions` a list of records in the priorDecisions shape), `run` (a run directory, alone, to resume), `models`, `concurrency`.",
    args: optional(TRIAGE_ARGS),
    run: (host, args, call) => runTriageFindings(host, args, call),
  },
  {
    name: 'audit',
    description:
      "craft's audit of a whole project by the `craft` binary (`craft audit run --backend opencode`): every git-tracked file as it stands, not a diff, each to its language profile, in batches of whole files; every Medium-and-above finding verified; beside the lenses, one agent per dimension over the whole scope; one report with a verdict; it posts nothing. As in the review, each task runs as a child session of this session on craft's read-only agents, on this session's model. It runs long. It answers with the verdict and the report's path, what it left unread or unjudged (INCOMPLETE until a resume reads it), or what stopped it and how to go on: this tool called again with `run` alone. Arguments, each the binary's flag of that name, all optional: `path` (paths from the repository root, space-separated, quoted when holding a space; absent, the whole project), `batch-bytes`, `lens-agents` (the lens agents one pass buys at most), `cwd` (a directory inside the repository to audit), `run` (a run directory, alone, to go on with it), `models`, `concurrency`, `dimensions` (\"false\" runs none of the agents that judge the whole scope at once — architecture, dead code, duplication, test health and, with Rust, its security, Miri, semver, build-matrix, dependency, unused-crate and crate-decomposition checks; a dimension that did not run leaves the audit INCOMPLETE at Warning until a resume runs it). Memory: recall with the `memory` skill as usual. If its memory backend is an MCP store — pinned by `CRAFT_MEMORY` or the `craft-memory:` line, or found by capability — the run's own agents cannot reach it, so always pass `recall` \"false\", write what you recalled (possibly an empty list, in the `priorDecisions` shape) to a JSON file and pass it as `prior-decisions` (never `-`); if that recall failed or was cut short, also pass `recall-degraded` (why, in a few words). If the backend is not MCP (harness, repo files or none), pass no memory arguments: the run recalls for itself. On a resume (`run`) pass no memory arguments.",
    args: optional(AUDIT_ARGS),
    run: (host, args, call) => runAudit(host, args, call),
  },
  {
    name: 'review',
    description:
      "craft's review of the current change by the `craft` binary (`craft review run --backend opencode`): the mechanical gate, review lenses per language profile, verification, one report and the `## Verdict` block; each task runs as a child session of this session on craft's read-only agents, on this session's model. It runs long. When the profile is missing, ask the user to set it up with review-init or continue without it; pass --without-profile only on their choice. Recall with the `memory` skill as usual. If its memory backend is an MCP store — pinned by `CRAFT_MEMORY` or the `craft-memory:` line, or found by capability — the run's own agents cannot reach it, so always pass `--no-recall`, write what you recalled (possibly an empty list, in the `priorDecisions` shape) to a file and pass `--prior-decisions <file>`; if that recall failed or was cut short, also pass `--recall-degraded=<why>`, quoted as one word, e.g. `'--recall-degraded=iskron_search refused'`. If the backend is not MCP (harness, repo files or none), pass no memory flags: the run recalls for itself. On a resume (`--run <dir>`) pass no memory flags. Arg `args` takes the review's flags as one string (for example `--base main`, `--depth light`, `--pr 123 --comment`, `--run <dir>` to resume — the answer names it so —, `--models <provider/model>`), or none.",
    args: { args: { optional: true } },
    run: (host, args, call) => runReview(host, args['args'] ?? '', call),
  },
]
