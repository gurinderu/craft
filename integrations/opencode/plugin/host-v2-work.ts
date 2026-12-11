// The work hook on 2.x (realm @nick/craft, node #290). There is no `chat.message`: the session `prompt` hook asks the
// binary and only records what it said for that session (work-said.ts, kept on disk by work-said-disk.ts); the `context`
// hook puts what the session has been told at the end of the system text of each of its model requests, and after it
// the plugin's own one-shot word, once. The human's message is never touched, so the lines are in no transcript and no
// history, and neither a compaction nor a restart of OpenCode erases them. A 2.x that refuses the `context` hook has
// nowhere to put them: the binary is asked as for a message with no part to put them on, and logs it so. Every failure
// is silence (#276).
import type { WorkHook } from './host.ts'
import type { V2Context, V2ContextHookInput, V2Event, V2Registration } from './opencode-v2.js'
import { craftAgent } from './work-hook.ts'
import { workSaid, type WorkSaid } from './work-said.ts'
import { saidStore } from './work-said-disk.ts'

/** Runs every release, a failed one skipping none of the rest; rejects with the first failure. */
export async function releaseAll(steps: readonly (() => Promise<unknown>)[]): Promise<void> {
  const failed = (await Promise.allSettled(steps.map(async step => step()))).find(r => r.status === 'rejected')
  if (failed) throw failed.reason
}

async function pump(events: AsyncIterator<V2Event>, work: WorkHook, said: WorkSaid): Promise<void> {
  for (let next = await events.next(); !next.done; next = await events.next()) {
    const { type, data } = next.value
    if (type === 'session.created') work.sessionCreated(data.sessionID, data.parentID, data.agent)
    else if (type === 'session.compaction.ended') await work.compacted(data.sessionID)
    else if (type === 'session.deleted') {
      said.drop(data.sessionID)
      work.sessionDeleted(data.sessionID)
    }
  }
}

/**
 * Ends a request's system text with what its session was told: the standing block, then a one-shot word once. craft's
 * own agents are told nothing, a session whose creation the plugin missed among them (realm @nick/craft, node #940).
 */
function tell(said: WorkSaid, input: V2ContextHookInput): void {
  if (!Array.isArray(input.system) || craftAgent(input.agent)) return
  const block = said.block(input.sessionID)
  if (block !== undefined) input.system.push({ type: 'text', text: block })
  const once = said.takeOnce(input.sessionID)
  if (once !== undefined) input.system.push({ type: 'text', text: once })
}

/**
 * The session's agent as 2.x records it, undefined when it cannot be read: the prompt hook names none, and the
 * `session.created` that does may not have been pumped yet (realm @nick/craft, node #940).
 */
async function agentOf(ctx: V2Context, sessionID: string): Promise<string | undefined> {
  try {
    return (await ctx.session.get({ sessionID })).agent
  } catch {
    return undefined
  }
}

/** The `context` hook ending each request of a told session; null on a 2.x that refuses it. */
async function hookTold(ctx: V2Context, said: WorkSaid): Promise<V2Registration | null> {
  try {
    return await ctx.session.hook('context', input => {
      try {
        tell(said, input)
      } catch {
        /* silence */
      }
    })
  } catch {
    return null
  }
}

/** The work hook's hooks on 2.x, what each session was told kept under `dir`; resolves to their disposer. */
export async function hookWork(ctx: V2Context, work: WorkHook, dir: string): Promise<() => Promise<void>> {
  // A records directory that cannot be kept is said once: on stderr, and to the session it was met in as the plugin's
  // own one-shot line, which the model reads and can tell the user.
  const said: WorkSaid = workSaid(
    saidStore(dir, undefined, undefined, (line, session) => {
      console.error(line)
      said.once(session, line)
    }),
  )
  const told = await hookTold(ctx, said)
  const placeable = told !== null
  const regs: V2Registration[] = told ? [told] : []
  const release = () => releaseAll(regs.map(reg => () => reg.dispose()))
  try {
    regs.push(
      await ctx.session.hook('prompt', async input => {
        try {
          const session = input.sessionID
          const deliver = (text: string, once?: boolean) => {
            if (once) said.once(session, text)
            else said.add(session, text)
            return true
          }
          await work.message(session, input.prompt.text, await agentOf(ctx, session), deliver, placeable)
        } catch {
          /* silence */
        }
      }),
    )
    const events = ctx.event.subscribe({ types: ['session.created', 'session.compaction.ended', 'session.deleted'] })[Symbol.asyncIterator]()
    pump(events, work, said).catch(() => {
      /* silence: the hook never costs the tools (realm @nick/craft, #276) */
    })
    return () => releaseAll([release, async () => events.return?.()])
  } catch (e) {
    await release().catch(() => undefined)
    throw e
  }
}
