// One run of the craft binary's own driver with its opencode backend, for the `review`, `triage-findings` and `audit`
// tools, run through the plugin's bin/craft (integrations/shared/craft-run.mjs; realm @nick/craft, nodes #499, #503,
// #616): the binary hands each task back to the plugin, which runs it as a child session of the calling session on
// craft's read-only agents, on both lines (review-children.ts; realm @nick/craft, nodes #627, #720), every tier on the
// calling session's model unless the flags name `--models` or the environment `CRAFT_OPENCODE_MODELS`, which the binary
// reads itself. The exit and the answer are the binary's (craft-run-answer.mjs answerText), its resume line in the
// tool's form (craft-run-resume.mjs). integrations/shared/ is loaded
// from the checkout the plugin is linked from when the tool runs, as the work hook loads its modules: a plugin copy
// without integrations/shared/ keeps its other tools.
import type { Outcome } from '../../shared/craft-run.mjs'
import type { Kind, Progress } from '../../shared/craft-run-events.mjs'
import { stripInflatedVariant, tierSpec } from './caller-models.ts'
import type { BinarySaid, Host, ModelRef, ToolAnswer, ToolCall } from './host.ts'
import { childCap, childTasks, taskAgents } from './review-children.ts'

const hasModels = (words: string[]) => words.some(w => w === '--models' || w.startsWith('--models='))

const hasExplicitModels = (words: string[]) => hasModels(words) || Boolean(process.env['CRAFT_OPENCODE_MODELS']?.trim())

/** The flags with the calling session's tiered models added, unless they or the environment name the models. */
function withCallerModel(forwarded: string[], caller: ModelRef | undefined, available: readonly ModelRef[]): string[] {
  return caller && !hasExplicitModels(forwarded) ? [...forwarded, '--models', tierSpec(caller, available)] : forwarded
}

/** The runtime's available models for sibling lookup, empty when unavailable or unreadable. */
async function availableModels(host: Host): Promise<readonly ModelRef[]> {
  if (!host.models) return []
  try {
    return await host.models()
  } catch {
    return []
  }
}

/** The calling session's model — none when there is no caller or it records none — or why it could not be read. */
async function callerOf(host: Host, sessionID: string | undefined): Promise<{ model?: ModelRef; note?: string }> {
  if (!sessionID) return {}
  try {
    const model = await host.callerModel(sessionID)
    return model ? { model } : {}
  } catch (e) {
    return {
      note: `Note: the calling session's model could not be read (${e instanceof Error ? e.message : String(e)}); a task the flags or CRAFT_OPENCODE_MODELS named no model for ran on whatever model OpenCode gives a child session with none.`,
    }
  }
}

/** How the call ends the run, and what it hears of it: its directory once named, that it has begun, and each progress as `line` words it. */
const heardBy = (call: ToolCall, begun: (p: Progress) => boolean, line: (p: Progress) => string) => ({
  ...(call.signal ? { signal: call.signal } : {}),
  ...(call.stop ? { stop: call.stop } : {}),
  onProgress: (p: Progress) => {
    if (p.run) call.identified?.(p.run)
    if (begun(p)) call.begun?.()
    call.progress?.(line(p))
  },
})

/**
 * What the binary said as it ended (host.ts). Its last event says whether the answer names the way to go on
 * (cli/bin/craft/src/run/events.rs, `says_next`); where that event was lost the answer is taken to, as a stop's does.
 */
function saidOf({ answer, result }: Outcome, finished: boolean): BinarySaid {
  if (!answer.trim()) return 'nothing'
  if (finished) return 'finished'
  return result?.['says_next'] === false ? 'ended' : 'cut'
}

/** What a tool reads its arguments with once integrations/shared/ is loaded. */
export interface Loaded {
  flagWords: (text: string) => string[]
  WRAPPER: string
  runFlags: typeof import('../../shared/craft-run-flags.mjs').runFlags
}

/** The binary's flags for the run, or the answer a check before it gave in its place (the review's profile check). */
export type Prepared = { flags: string[] } | { answer: ToolAnswer }

/**
 * `craft <kind> run --backend opencode --events json --delegate <flags> --agents <listed>` to its end, each task a
 * child session of the caller. Refused before integrations/shared/ is even loaded when the agents cannot be listed or
 * lack `review-task`; then `prepare` reads the tool's arguments into the flags, or answers in the run's place.
 */
export async function runOnBinary(host: Host, kind: Kind, call: ToolCall, prepare: (loaded: Loaded) => Promise<Prepared>): Promise<ToolAnswer> {
  const listed = await taskAgents(host)
  if ('refused' in listed) return { title: `craft ${kind}: INCOMPLETE`, output: listed.refused }
  const run = await import('../../shared/craft-run.mjs')
  const { runFlags } = await import('../../shared/craft-run-flags.mjs')
  const { begun, progressLine } = await import('../../shared/craft-run-events.mjs')
  const { answerText, endOf, finishedOf, summaryOf } = await import('../../shared/craft-run-answer.mjs')
  const { inToolForm } = await import('../../shared/craft-run-resume.mjs')
  const prepared = await prepare({ flagWords: run.flagWords, WRAPPER: run.WRAPPER, runFlags })
  if ('answer' in prepared) return prepared.answer
  const { flags } = prepared
  const caller = await callerOf(host, call.sessionID)
  const explicit = hasExplicitModels(flags)
  const available = caller.model && !explicit ? await availableModels(host) : []
  const fallback = !explicit && caller.model ? stripInflatedVariant(caller.model) : caller.model
  const outcome = await run.runCraft({
    kind,
    backend: 'opencode',
    args: [...withCallerModel(flags, caller.model, available), '--agents', listed.agents.join(',')],
    cwd: host.directory,
    ...heardBy(call, begun, p => progressLine(p, kind)),
    onTask: childTasks(host, call.sessionID, fallback, childCap(flags), kind),
  })
  call.answered?.(saidOf(outcome, finishedOf(outcome)))
  const answer = inToolForm(answerText(outcome, kind), 'opencode')
  // The word the end is titled by: the review's verdict, the triage's or the audit's end.
  const end = kind === 'review' ? summaryOf(outcome).verdict : endOf(outcome, kind)
  return { title: `craft ${kind}: ${end}`, output: caller.note ? `${answer}\n\n${caller.note}` : answer }
}

export type FlagArgs = Record<string, string | undefined>

/** A triage's or an audit's named arguments as the binary's flags (craft-run-flags.mjs), or the refusal in its place. */
export function namedFlags(kind: 'triage' | 'audit', args: FlagArgs): (loaded: Loaded) => Promise<Prepared> {
  return ({ runFlags }) => {
    const read = runFlags(kind, args)
    return Promise.resolve('refused' in read ? { answer: { title: `craft ${kind}: INCOMPLETE`, output: read.refused } } : read)
  }
}
