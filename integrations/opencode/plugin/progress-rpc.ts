// The server side of the review's footer line on OpenCode 2.x (realm @nick/craft, node #512): the `craft.review` RPC
// registered once at setup through `ctx.rpc` (observed on opencode 2.2.7, node #503), and a run's progress
// emitted on it for the TUI plugin to draw. Nothing here reaches the model's context. A 2.x without `ctx.rpc`, a
// refused registration or a failed emit only cost the line: the tool runs and answers as before.
import type { ToolAnswer, ToolCall } from './host.ts'
import type { V2Context } from './opencode-v2.js'
import { PROCESS, type Run } from './process-wide.ts'
import { PROGRESS, REVIEW_RPC, type ReviewProgress } from './review-rpc.mjs'

/** Where progress goes; never throws. */
export type Say = (progress: ReviewProgress) => void

export interface ProgressChannel {
  say: Say
  dispose(): Promise<void>
}

const SILENT: ProgressChannel = { say: () => undefined, dispose: () => Promise.resolve() }

/** The `craft.review` channel on this server, or a silent one where it cannot be registered. */
export async function progressChannel(ctx: V2Context): Promise<ProgressChannel> {
  const rpc = ctx.rpc
  if (typeof rpc?.register !== 'function') return SILENT
  try {
    const reg = await rpc.register(REVIEW_RPC, {})
    return {
      say: progress => {
        try {
          Promise.resolve(reg.events.emit(PROGRESS, progress)).catch(() => undefined)
        } catch {
          /* a lost line, never a failed tool */
        }
      },
      dispose: () => Promise.resolve(reg.dispose()).catch(() => undefined),
    }
  } catch {
    return SILENT
  }
}

/** The answer's line for the footer's end: its title, or a string answer's first line. */
const endLine = (name: string, answer: string | ToolAnswer) =>
  typeof answer === 'string' ? (answer.split('\n').find(l => l.trim()) ?? `${name}: done`) : answer.title

/** How often a run's line is said again with its new age, so it does not look frozen while no event comes. */
const TICK_MS = 10_000

/** A run's age as the line shows it: `40s`, `12m 5s`, `1h 2m`. */
export function age(ms: number): string {
  const s = Math.floor(ms / 1000)
  if (s < 60) return `${String(s)}s`
  const m = Math.floor(s / 60)
  return m < 60 ? `${String(m)}m ${String(s % 60)}s` : `${String(Math.floor(m / 60))}h ${String(m % 60)}m`
}

/**
 * Does a run's work with its progress kept on `run` and said under the calling session and the run's own id, on the
 * channel of the directory's newest setup, else on `say`: each progress line with the run's age, the last one again
 * every `tickMs`, then one `done` line — the answer's title, or why it stopped. A run that said no progress says no end
 * either.
 */
export async function withProgress(
  run: Run,
  say: Say | undefined,
  work: (progress: NonNullable<ToolCall['progress']>) => Promise<string | ToolAnswer>,
  tickMs = TICK_MS,
): Promise<string | ToolAnswer> {
  const { id, tool, sessionID, directory, startedAt } = run
  const tell = (line: string, done: boolean) => {
    ;(PROCESS.says.get(directory) ?? say)?.({ sessionID, line, done, run: id })
  }
  const again = () => {
    if (run.line) tell(`${run.line} · ${age(Date.now() - startedAt)}`, false)
  }
  const ticker = setInterval(again, tickMs)
  ticker.unref()
  // An aborted call ends before its process does: what that still says would bring the line back, with no end to clear it.
  let over = false
  const end = (line: string) => {
    over = true
    clearInterval(ticker)
    if (run.line) tell(line, true)
  }
  try {
    const answer = await work(line => {
      if (over) return
      run.line = line
      again()
    })
    end(endLine(tool, answer))
    return answer
  } catch (error) {
    end(`${tool}: stopped — ${error instanceof Error ? error.message : String(error)}`)
    throw error
  }
}
