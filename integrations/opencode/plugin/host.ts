// The host interface: everything craft's OpenCode workflows need from OpenCode, and nothing else. Two sides
// implement it — host-v1.ts on the 1.x plugin API (the SDK `client` and `tool()`), host-v2.ts on the 2.x one
// (`ctx.tool`, `ctx.session`, `ctx.event`) — and index.ts hands each runtime its own side from one module.
// The workflows (the binary's runs: binary-run.ts) and the work hook's core
// see only these types, so they are tested once, against a fake host.

import { failureKind, type ProviderSide } from './child-failure.ts'
import type { Spend } from './child-spend.ts'

// A model as both runtimes name it: OpenCode's `providerID/modelID`. Absent means the session's own model.
export interface ModelRef {
  providerID: string
  modelID: string
  // 2.x's `#variant` of the model, when one is named.
  variant?: string
}

export interface ChildRequest {
  // Shown as the child session's title.
  title: string
  // An OpenCode agent's name; "" means the default agent of a new session.
  agent: string
  prompt: string
  model?: ModelRef
  // The session the child nests under (OpenCode's parentID): the one that called the tool, when known.
  parentID?: string
  // Called with the child session's id as soon as it exists, before the prompt runs.
  onSession?: (id: string) => void
  // Evidence from a host model request or response, separate from the requested model above.
  onIdentity?: (identity: { actual_agent?: string; actual_models?: string[]; identity_source: string }) => void
  // What the child spent, by its session's totals (child-spend.ts), once its loop succeeded; never called where the
  // runtime's records are not read (1.x), so its spend stays unknown.
  onSpend?: (spend: Spend) => void
  // Aborted when the caller gives up (its deadline): the host stops the child session and gives up on its reply.
  signal?: AbortSignal
}

/**
 * A child session whose agent loop did not succeed: the runtime's error by its type and message when it failed
 * (realm @nick/craft, node #626), else the outcome it ended with (2.x's `interrupted`, or one its reader does not know).
 * Beside its type, the provider's status and its body's codes when the runtime kept them (child-failure.ts; node #639).
 * Both sides throw it; the binary reads its wording (`cli/bin/craft/src/run/outcome.rs`), and a review's task that
 * failed so is not tried again (review-children.ts).
 */
export class ChildSessionFailed extends Error {
  constructor(
    readonly type: string,
    readonly detail: string,
    side?: ProviderSide,
  ) {
    super(`the child session failed (${failureKind(type, side)})${detail ? `: ${detail}` : ''}`)
    this.name = 'ChildSessionFailed'
  }
}

// Where the workflows run and how they read it. `sh` runs one read-only probe through `bash -lc` in
// `directory` and returns its trimmed stdout, or "" when it failed (shell.mjs; both sides share it).
export interface Host {
  readonly directory: string
  readonly worktree: string
  sh(cmd: string): Promise<string>
  // Run one child session to its end and return its final text ("" when it said nothing). Throws when the
  // runtime refuses the session; a hang is the caller's to bound (review-children.ts).
  runChild(req: ChildRequest): Promise<string>
  // The model a session runs on, as the runtime records it; undefined when it records none (the runtime's default).
  callerModel(sessionID: string): Promise<ModelRef | undefined>
  // The agents the runtime has, by id (2.x) or name (1.x).
  agents?(): Promise<string[]>
  // The models the runtime lists as available (`providerID/modelID`), for sibling tier lookup.
  models?(): Promise<readonly ModelRef[]>
}

/**
 * What the binary said as it ended: the answer of a run finished whole; that of one cut short, saying how to go on
 * (`cut`) or saying no way, its run over (`ended`); or nothing.
 */
export type BinarySaid = 'finished' | 'cut' | 'ended' | 'nothing'

// The tool call as the runtime hands it over: the session that called the tool, the signal that aborts the call, and
// where a running tool says how far it got (1.x shows a renewed TUI notification, host-v1-progress.ts;
// 2.x a line in the TUI's footer, progress-rpc.ts).
export interface ToolCall {
  sessionID?: string
  signal?: AbortSignal
  // Asks the run to stop and waits for its answer, where `signal` drops the answer (run-control.ts, background.ts).
  stop?: AbortSignal
  // Called with the run directory once the binary named it: a resume takes it from then on.
  identified?(run: string): void
  // Called once the run has begun: the binary can no longer refuse what it was asked. It may come again.
  begun?(): void
  // Called as the binary ended, with what it said.
  answered?(said: BinarySaid): void
  progress?(title: string): void
}

// A tool's answer with a title of its own, where the runtime shows one (1.x); 2.x takes only the output.
export interface ToolAnswer {
  title: string
  output: string
}

// A tool both runtimes register. Every argument is a string; each side builds its own schema from `args`.
export interface ToolSpec {
  name: string
  description: string
  args: Record<string, { optional: boolean; description?: string }>
  run(host: Host, args: Record<string, string | undefined>, call: ToolCall): Promise<string | ToolAnswer>
}

// craft's hook at the moment of work, as the runtimes feed it (work-hook.ts). `deliver` places the lines the
// hook wants said — on 1.x a synthetic part of the message, on 2.x the session's record its model requests' system text
// is given (work-said.ts) — and answers whether it could; `once` marks the plugin's own one-shot word, which 2.x gives
// the session's next request only. `placeable` says beforehand whether it can, so the decision's log line is written
// once, by the craft binary (realm @nick/craft, nodes #550, #290). `sessionCreated` names a session as it is created: a
// subagent's parent, and its agent where the runtime names it, a top-level session's too (#940); `sessionDeleted` forgets it.
export interface WorkHook {
  sessionCreated(id: string, parent: string | undefined, agent?: string): void
  sessionDeleted(id: string): void
  compacted(session: string): Promise<void>
  message(session: string, prompt: string, agent: string | undefined, deliver: (text: string, once?: boolean) => boolean, placeable?: boolean): Promise<void>
}

// The tool's arguments as the runtime hands them over: only the declared string fields survive.
export function stringArgs(spec: ToolSpec, input: unknown): Record<string, string | undefined> {
  const out: Record<string, string | undefined> = {}
  const record = typeof input === 'object' && input !== null ? (input as Record<string, unknown>) : {}
  for (const key of Object.keys(spec.args)) {
    const value = record[key]
    out[key] = typeof value === 'string' ? value : undefined
  }
  return out
}
