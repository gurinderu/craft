// The 2.x side of the host (host.ts), on the surface opencode-v2.d.ts pins: `ctx.session` runs child sessions,
// `ctx.tool` registers the tools with a JSON Schema input (no Effect, no zod: 2.2.7 accepts plain JSON Schema),
// and the work hook's `prompt` and `context` hooks plus `ctx.event` are host-v2-work.ts's.
import { homedir } from 'node:os'
import path from 'node:path'
import { ChildSessionFailed, stringArgs, type ChildRequest, type Host, type ModelRef, type ToolAnswer, type ToolSpec, type WorkHook } from './host.ts'
import type { V2Context, V2Message, V2ModelRef, V2ToolDefinition } from './opencode-v2.js'
import { shellIn } from './shell.mjs'
import { launch, lateStorage } from './background.ts'
import { progressChannel, type ProgressChannel, type Say } from './progress-rpc.ts'
import { PROCESS } from './process-wide.ts'
import { keepsChildrenQuiet, quietChild } from './quiet-child.ts'
import { reportStray } from './run-delivery.ts'
import { RUN_CONTROL } from './tools.ts'
import { observeIdentity } from './child-identity.ts'
import { UNKNOWN, sessionSpend } from './child-spend.ts'
import { field } from './host-v1-read.ts'
import { hookWork, releaseAll } from './host-v2-work.ts'

export { ChildSessionFailed }

// How long to wait between reads of a child session that is not yet done, and how many reads before giving
// up. The caller's own deadline (review-children.ts) is the real bound; this only keeps the loop from
// outliving it by much.
const POLL_MS = 500
const MAX_POLLS = 3 * 60 * 60 * 2

const pause = (ms: number) => new Promise<void>(resolve => setTimeout(resolve, ms))

const textOf = (message: V2Message | undefined) =>
  (message?.content ?? [])
    .filter(c => c.type === 'text' && typeof c.text === 'string')
    .map(c => c.text)
    .join('\n')
    .trim()

// The outcome an idle entry has when the loop succeeded; 2.2.7's are `succeeded`, `failed` and `interrupted` (read from
// its session schema, realm @nick/craft, node #627).
const SUCCEEDED = 'succeeded'

// A failed loop's error as the child's failure, the provider's status and body beside its type (child-failure.ts).
function failedChild(error: V2Message['error']): ChildSessionFailed {
  return new ChildSessionFailed(error?.type || 'unknown', error?.message ?? '', { status: error?.status, body: error?.response?.body })
}

// The session's reply once its agent loop is idle: the text of the last assistant message before the `idle` entry that
// ends the context (observed on 2.2.7, realm @nick/craft, node #626), "" when it said nothing; null while that entry is
// not there, the loop still running. An assistant message alone is no reply: one that ends a step mid-loop looks finished
// too. Only a succeeded loop has a reply: a failed one throws its error, any other outcome throws that outcome.
export function finishedReply(messages: readonly V2Message[]): string | null {
  const last = messages.at(-1)
  if (last?.type !== 'idle') return null
  if (last.outcome === 'failed') throw failedChild(last.error)
  if (last.outcome !== SUCCEEDED) throw new ChildSessionFailed(`outcome ${last.outcome ?? 'none'}`, 'the agent loop ended without succeeding')
  return textOf([...messages].reverse().find(m => m.type === 'assistant'))
}

const STOPPED = 'the child session was stopped at its deadline'

// `work`, or a rejection as soon as `signal` aborts, or at once when it already has: a `wait` that never returns does not
// hold the loop past the abort. Its listener goes once the race settles, so the polls do not pile them up on the signal.
function untilAbort<T>(work: Promise<T>, signal: AbortSignal | undefined): Promise<T> {
  if (!signal) return work
  if (signal.aborted) {
    // Not raced, so its own failure is handled here: never an unhandled rejection in the host.
    work.catch(() => undefined)
    return Promise.reject(new Error(STOPPED))
  }
  let onAbort = () => {}
  const aborted = new Promise<never>((_, reject) => {
    onAbort = () => reject(new Error(STOPPED))
    signal.addEventListener('abort', onAbort, { once: true })
  })
  return Promise.race([work, aborted]).finally(() => signal.removeEventListener('abort', onAbort))
}

/** How a child is polled and stopped: tests shorten the bounds and hear the log. */
export interface Polling {
  pollMs: number
  maxPolls: number
  // How long a stop is waited for before it is said unconfirmed.
  interruptMs: number
  log: (line: string) => void
}

const POLLING: Polling = { pollMs: POLL_MS, maxPolls: MAX_POLLS, interruptMs: 10_000, log: line => console.error(line) }

/**
 * The session's agent loop stopped, waited for at most `interruptMs`: a stop that failed or was not confirmed in time is
 * logged, never thrown — the child may then still be running.
 */
async function interrupted(ctx: V2Context, sessionID: string, p: Polling): Promise<void> {
  let timer: ReturnType<typeof setTimeout> | undefined
  const late = new Promise<'late'>(resolve => {
    timer = setTimeout(() => resolve('late'), p.interruptMs)
  })
  try {
    const got = await Promise.race([ctx.session.interrupt({ sessionID }).then(() => 'done' as const), late])
    if (got === 'late') p.log(`craft: child session ${sessionID} did not confirm its stop within ${String(p.interruptMs)} ms; it may still be running`)
  } catch (e) {
    p.log(`craft: child session ${sessionID} could not be stopped (${e instanceof Error ? e.message : String(e)}); it may still be running`)
  } finally {
    clearTimeout(timer)
  }
}

// `wait` resolves at once on 2.2.7 (realm @nick/craft, node #626), so the context is read until its `idle` entry says the
// loop ended; between reads the loop pauses `pollMs`. An abort (the caller's deadline) ends the polling, even mid-`wait`:
// the session itself is interrupted by `stopOnAbort`. Polling given up after `maxPolls` stops the session first, so no
// loop outlives its reader. Once a reply is read, the session's totals say what the loop spent (`onSpend`): a session
// that cannot be read, or is not read before the abort, leaves the spend unknown, and the reply stands.
async function awaitReply(ctx: V2Context, sessionID: string, p: Polling, req: ChildRequest): Promise<string> {
  const { signal, onSpend } = req
  for (let i = 0; i < p.maxPolls; i++) {
    if (signal?.aborted) throw new Error(STOPPED)
    await untilAbort(ctx.session.wait({ sessionID }), signal)
    if (signal?.aborted) throw new Error(STOPPED)
    const reply = finishedReply(await ctx.session.context({ sessionID }))
    if (reply !== null) {
      if (onSpend)
        onSpend(
          await untilAbort(
            Promise.resolve().then(() => ctx.session.get({ sessionID })),
            signal,
          ).then(sessionSpend, () => UNKNOWN),
        )
      return reply
    }
    await pause(p.pollMs)
  }
  await interrupted(ctx, sessionID, p)
  return ''
}

// On abort, interrupt the session's agent loop (`session.interrupt`, observed on opencode 2.2.7); the returned function
// stops listening.
function stopOnAbort(ctx: V2Context, sessionID: string, signal: AbortSignal | undefined): () => void {
  const stop = () => {
    ctx.session.interrupt({ sessionID }).catch(() => undefined)
  }
  signal?.addEventListener('abort', stop, { once: true })
  return () => signal?.removeEventListener('abort', stop)
}

/** A model as 2.x names it, its variant kept. */
const v2Model = (m: ModelRef): V2ModelRef => ({ providerID: m.providerID, id: m.modelID, ...(m.variant ? { variant: m.variant } : {}) })

/** What `session.create` is given for a child: what the request names, and what keeps a nested one from waking its parent. */
const createInput = (req: ChildRequest, version: string) => ({
  title: req.title,
  ...(req.agent ? { agent: req.agent } : {}),
  ...(req.model ? { model: v2Model(req.model) } : {}),
  ...(req.parentID ? { parentID: req.parentID, ...(keepsChildrenQuiet(version) ? quietChild() : {}) } : {}),
})

/** Validated `ModelRef`s from a 2.x `model.list()` response, skipping non-list shapes or malformed entries. */
function listedModels(res: unknown): ModelRef[] {
  const data = field(res, 'data')
  if (!Array.isArray(data)) return []
  const out: ModelRef[] = []
  for (const m of data) {
    const providerID = field(m, 'providerID')
    const modelID = field(m, 'id')
    if (typeof providerID === 'string' && providerID && typeof modelID === 'string' && modelID) out.push({ providerID, modelID })
  }
  return out
}

export function v2Host(ctx: V2Context, pollMs = POLL_MS, polling: Partial<Omit<Polling, 'pollMs'>> = {}): Host {
  const p: Polling = { ...POLLING, ...polling, pollMs }
  const directory = ctx.location.directory
  return {
    directory,
    worktree: ctx.location.project?.directory ?? directory,
    sh: shellIn(directory),
    async runChild(req) {
      // A task already given up is never started; one given up while its session was made is never prompted.
      if (req.signal?.aborted) throw new Error(STOPPED)
      const session = await ctx.session.create(createInput(req, ctx.app.version))
      req.onSession?.(session.id)
      if (req.signal?.aborted) throw new Error(STOPPED)
      const unlisten = stopOnAbort(ctx, session.id, req.signal)
      const unobserve = await observeIdentity(ctx, session.id, req.onIdentity)
      try {
        await ctx.session.prompt({ sessionID: session.id, text: req.prompt })
        return await awaitReply(ctx, session.id, p, req)
      } catch (e) {
        // A loop that ended failed needs no stop; any other break stops the child before the caller may retry it.
        if (!(e instanceof ChildSessionFailed)) await interrupted(ctx, session.id, p)
        throw e
      } finally {
        unlisten()
        await unobserve()
      }
    },
    async agents() {
      return (await ctx.agent.list()).data.map(a => a.id)
    },
    async models() {
      if (!ctx.model) return []
      return listedModels(await ctx.model.list())
    },
    // The session's own model, set at creation or by a switch (observed on opencode 2.2.7); none when it has none.
    async callerModel(sessionID) {
      const model = (await ctx.session.get({ sessionID })).model
      return model ? { providerID: model.providerID, modelID: model.id, ...(model.variant ? { variant: model.variant } : {}) } : undefined
    },
  }
}

const textAnswer = (answer: string | ToolAnswer) => ({ content: [{ type: 'text' as const, text: typeof answer === 'string' ? answer : answer.output }] })

/** A tool as 2.x takes it, `execute` its call. */
function definition(spec: ToolSpec, execute: V2ToolDefinition['execute']): V2ToolDefinition {
  const properties = Object.fromEntries(
    Object.entries(spec.args).map(([k, a]) => [k, { type: 'string', ...(a.description ? { description: a.description } : {}) }]),
  )
  const required = Object.entries(spec.args)
    .filter(([, a]) => !a.optional)
    .map(([k]) => k)
  return { name: spec.name, description: spec.description, input: { type: 'object', properties, required, additionalProperties: false }, execute }
}

// A tool that runs the binary: its call returns once the run has started, where the answer can come later (background.ts).
// `say` carries the run's progress to the TUI's footer (progress-rpc.ts; realm @nick/craft, node #512).
export function v2Tool(ctx: V2Context, host: Host, spec: ToolSpec, say?: Say): V2ToolDefinition {
  return definition(spec, async (input, { sessionID, signal }) =>
    textAnswer(await launch({ ctx, tool: spec.name, sessionID, signal, say, work: call => spec.run(host, stringArgs(spec, input), call) })),
  )
}

/** The runs' state and stop as a tool: answered at once. */
const controlTool = (host: Host) =>
  definition(RUN_CONTROL, async (input, { sessionID }) => textAnswer(await RUN_CONTROL.run(host, stringArgs(RUN_CONTROL, input), { sessionID })))

/** The ends an earlier server left undelivered in this directory, put into their sessions; not waited for, never thrown. */
function reportEarlier(ctx: V2Context): void {
  const storage = lateStorage(ctx)
  if (!storage) return
  reportStray(ctx, storage).catch((e: unknown) => {
    console.error(`craft: the runs an earlier server left could not be reported: ${e instanceof Error ? e.message : String(e)}`)
  })
}

/**
 * Everything the 2.x runtime gets from `setup()`: the tools and the work hook; resolves to their disposer. The progress
 * channel is `shared`'s when the caller passes one, which then disposes it; else its own. `saidDir` is where the work hook
 * keeps what each session was told (host-v2-work.ts).
 */
export async function v2Setup(
  ctx: V2Context,
  tools: readonly ToolSpec[],
  work: WorkHook,
  shared?: ProgressChannel,
  saidDir: string = path.join(homedir(), '.craft', 'said'),
): Promise<() => Promise<void>> {
  const host = v2Host(ctx)
  const channel = shared ?? (await progressChannel(ctx))
  const toolReg = await ctx.tool.transform(editor => {
    for (const spec of tools) editor.add(v2Tool(ctx, host, spec, channel.say))
    editor.add(controlTool(host))
  })
  PROCESS.says.set(ctx.location.directory, channel.say)
  reportEarlier(ctx)
  const unhook = await hookWork(ctx, work, saidDir).catch(() => async () => {})
  return () => releaseAll([() => toolReg.dispose(), unhook, ...(shared ? [] : [() => channel.dispose()])])
}
