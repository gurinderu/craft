// The end of a background run as the message that carries it into the calling session (background.ts): its words, its
// delivery with a bounded number of tries, and the report of a run whose server went away.
import type { ToolAnswer } from './host.ts'
import type { V2Context, V2Storage } from './opencode-v2.js'
import { PROCESS, type Run } from './process-wide.ts'
import { dropRecord, strayRecords, type RunRecord } from './run-records.ts'

export type Answer = string | ToolAnswer
export type End = { answer: Answer } | { error: unknown }

/** How a run is waited for and its end delivered: tests shorten the waits and hear the log. */
export interface Pace {
  // How long a launched binary may take to name its run or refuse before the call returns anyway.
  startMs: number
  // The waits between the tries of a delivery.
  retryMs: readonly number[]
  log: (line: string) => void
}

export const PACE: Pace = { startMs: 5000, retryMs: [1000, 5000, 15_000, 60_000], log: line => console.error(line) }

export const messageOf = (e: unknown) => (e instanceof Error ? e.message : String(e))
const outputOf = (answer: Answer) => (typeof answer === 'string' ? answer : answer.output)

const KIND: Record<string, string> = { 'triage-findings': 'triage' }

/** The call that goes on with a run, in the tool's form; or that it is to be started anew when its directory is unknown. */
async function goOn(tool: string, dir: string | undefined): Promise<string> {
  if (dir === undefined) return `Its run directory was never named, so there is nothing to resume: call the \`${tool}\` tool again as before.`
  const command = `\`craft ${KIND[tool] ?? tool} run --backend opencode --run '${dir.replaceAll("'", "'\\''")}'\``
  try {
    const { inToolForm } = await import('../../shared/craft-run-resume.mjs')
    return `To go on with it: ${inToolForm(command, 'opencode')}.`
  } catch {
    return `To go on with it: the \`${tool}\` tool again with its run directory, ${dir}.`
  }
}

type Message = { text: string; title: string }

const wrapped = (tool: string, id: string, state: string, text: string) =>
  `<background-result kind="craft-${tool}" run="${id}" state="${state}">\n${text}\n</background-result>`

/** What a run that did not come to its own end says: `why`, what it said, and how to go on where that does not name it. */
async function cutShort(run: Pick<Run, 'id' | 'tool' | 'dir'>, state: string, why: string, said = ''): Promise<Message> {
  // The binary's own answer to a stop names the resume, or says that there is none; one killed on its way out does not.
  const told = said !== '' && said.includes(run.dir ?? '')
  const parts = [why, said, told ? '' : await goOn(run.tool, run.dir)].filter(Boolean)
  return { text: wrapped(run.tool, run.id, state, parts.join('\n\n')), title: `craft ${run.tool}: ${state}` }
}

/** The run's end as its message: exactly what the tool answered, or why it was cut short. */
export function endMessage(run: Run, end: End): Promise<Message> {
  if (run.stop.signal.aborted) {
    return cutShort(run, 'stopped', 'The run was stopped on request before its end.', 'answer' in end ? outputOf(end.answer) : '')
  }
  if ('error' in end) return cutShort(run, 'failed', `The run failed: ${messageOf(end.error)}`)
  const title = typeof end.answer === 'string' ? `craft ${run.tool}` : end.answer.title
  return Promise.resolve({ text: wrapped(run.tool, run.id, 'completed', outputOf(end.answer)), title })
}

const lostMessage = (record: RunRecord) =>
  cutShort(
    record,
    'lost',
    `The run was lost: OpenCode stopped while it was going (started ${new Date(record.startedAt).toISOString()}). It reached no end, so there is no verdict or plan. Tell the user, and go on with it only if they want it.`,
  )

const isGone = (e: unknown) => typeof e === 'object' && e !== null && '_tag' in e && e._tag === 'SessionNotFoundError'

/** `send`, tried again after each wait unless the session is gone; the last failure, or undefined once it went through. */
async function tried(send: () => Promise<unknown>, waits: readonly number[]): Promise<{ failed: unknown } | undefined> {
  let failed: unknown
  for (const wait of [0, ...waits]) {
    if (wait) await new Promise(resolve => setTimeout(resolve, wait))
    try {
      await send()
      return undefined
    } catch (e) {
      failed = e
      if (isGone(e)) break
    }
  }
  return { failed }
}

/**
 * The record's message put into the calling session, then the record dropped. A session that is gone has nobody to tell;
 * any other failure is logged and leaves the record for the next setup.
 */
export async function deliver(ctx: V2Context, storage: V2Storage, record: RunRecord, message: Message, pace: Pace): Promise<void> {
  const { id, sessionID, messageID } = record
  const send = async () => {
    await ctx.session.synthetic?.({ sessionID, id: messageID, text: message.text, description: message.title, metadata: { source: 'craft', run: id } })
  }
  const lost = await tried(send, pace.retryMs)
  if (lost) pace.log(`craft: the end of ${id} could not be put into session ${sessionID}: ${messageOf(lost.failed)}`)
  if (lost && !isGone(lost.failed)) return
  // A record that stays is delivered again under the same message id, which adds nothing.
  await dropRecord(storage, id).catch((e: unknown) => {
    pace.log(`craft: the record of ${id} could not be removed: ${messageOf(e)}`)
  })
}

/** Reports, once each, the runs of this directory that no running process owns: an undelivered end, or that it was lost. */
export async function reportStray(ctx: V2Context, storage: V2Storage, pace: Pace = PACE): Promise<void> {
  for (const record of await strayRecords(ctx, storage, id => PROCESS.runs.has(id))) {
    const { text, title = `craft ${record.tool}` } = record
    await deliver(ctx, storage, record, text === undefined ? await lostMessage(record) : { text, title }, pace)
  }
}
