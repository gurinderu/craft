// craft's long tools on OpenCode 2.x without holding the caller's turn (realm @nick/craft, nodes #1092, #1093): a call
// returns once its run has begun — past what the binary can refuse it for — and the end comes later as a message that
// wakes the calling session (run-delivery.ts). Every call is tracked (process-wide.ts), so its progress, state and stop
// (run-control.ts) follow the run; one that must not return early (`earlyStorage`) is awaited to its end as before.
import { randomBytes, randomUUID } from 'node:crypto'
import type { BinarySaid, ToolCall } from './host.ts'
import type { V2Context, V2Storage } from './opencode-v2.js'
import { endsWithItsTurn, startOf } from './process-info.ts'
import { PROCESS, type Run } from './process-wide.ts'
import { withProgress, type Say } from './progress-rpc.ts'
import { keepsChildrenQuiet } from './quiet-child.ts'
import { deliver, discard, endMessage, messageOf, PACE, type Answer, type End, type Pace } from './run-delivery.ts'
import { saveRecord, type RunRecord } from './run-records.ts'

/** The plugin storage of a 2.x that can take a late answer, or undefined. */
export function lateStorage(ctx: V2Context): V2Storage | undefined {
  return typeof ctx.session.synthetic === 'function' && typeof ctx.storage?.set === 'function' ? ctx.storage : undefined
}

const asksToWait = () => !['', '0'].includes(process.env['CRAFT_OPENCODE_WAIT'] ?? '')

/**
 * Where the run's record is kept when the call may return before its end, or undefined when it must wait: the user asked
 * so, the host cannot take a late answer or would wake the caller for every child, the server ends with the turn, or
 * the caller is itself a child, whose "started" its parent would take for the result.
 */
async function earlyStorage(l: Launch): Promise<V2Storage | undefined> {
  const storage = lateStorage(l.ctx)
  if (!storage || asksToWait() || !keepsChildrenQuiet(l.ctx.app.version) || (await (l.headless ?? endsWithItsTurn)())) return undefined
  try {
    return (await l.ctx.session.get({ sessionID: l.sessionID })).parentID === undefined ? storage : undefined
  } catch {
    return undefined
  }
}

/** What the call answers once its run has started. */
function startedAnswer(run: Run): Answer {
  const where = run.dir === undefined ? 'its run directory is not named yet (`craft-run` tells it later)' : `its run directory is ${run.dir}`
  return {
    title: `craft ${run.tool}: started`,
    output: `craft's \`${run.tool}\` run ${run.id} has started and goes on in the background; ${where}. This is not its answer: there is no verdict or plan yet.

Its answer will arrive by itself as a message in this session, headed \`<background-result kind="craft-${run.tool}" run="${run.id}">\`, and wake you. Until then do not poll, sleep or start it again. Tell the user it is running and end your turn, or go on with other work that leaves the files under review as they are: the run reads the checkout as it goes. The user sees its progress in the prompt's footer. When the user asks, the \`craft-run\` tool tells its state (\`action\` "status") or stops it (\`action\` "stop").`,
  }
}

/** One call of a craft tool: who called, how it runs, and where its progress goes. */
export interface Launch {
  ctx: V2Context
  tool: string
  sessionID: string
  signal: AbortSignal
  say?: Say | undefined
  work: (call: ToolCall) => Promise<Answer>
  headless?: () => Promise<boolean>
  pace?: Partial<Pace>
}

const newRun = (l: Launch): Run => ({
  id: `${l.tool}-${randomBytes(3).toString('hex')}`,
  tool: l.tool,
  sessionID: l.sessionID,
  directory: l.ctx.location.directory,
  startedAt: Date.now(),
  line: '',
  stop: new AbortController(),
  ended: false,
})

/** `signal` handed on until released: what a call's abort does while the call is awaited, and no longer. */
function heldBy(signal: AbortSignal) {
  const held = new AbortController()
  const abort = () => {
    held.abort(signal.reason)
  }
  if (signal.aborted) abort()
  else signal.addEventListener('abort', abort, { once: true })
  return {
    signal: held.signal,
    release: () => {
      signal.removeEventListener('abort', abort)
    },
  }
}

/**
 * The run's work begun: its end, never a rejection, and `underway` once the run has begun, past what the binary can refuse
 * the call for. No clock says so: a binary still being fetched, or a slow look at a pull request, may end in a refusal,
 * which is the call's own answer.
 */
function begin(l: Launch, run: Run, signal: AbortSignal) {
  let started = () => {}
  const underway = new Promise<undefined>(resolve => {
    started = () => {
      resolve(undefined)
    }
  })
  const call = {
    sessionID: l.sessionID,
    signal,
    stop: run.stop.signal,
    begun: () => {
      started()
    },
    identified: (dir: string) => {
      // A process that outlives its interrupted call may still name it: the run is over, its record dropped.
      if (run.ended || run.dir === dir) return
      run.dir = dir
      run.named?.()
    },
    answered: (said: BinarySaid) => {
      run.said = said
    },
  }
  const end: Promise<End> = withProgress(run, l.say, progress => l.work({ ...call, progress }))
    .then(
      answer => ({ answer }),
      (error: unknown) => ({ error }),
    )
    .finally(() => {
      run.ended = true
    })
  return { end, underway }
}

interface Kept {
  record: RunRecord
  // Keeps the record as the run stands: whether it was kept.
  keep: () => Promise<boolean>
  // Removes the record for good, after every write asked for before.
  drop: () => Promise<void>
}

/** What keeps the run's record and drops it, one after another. A write that fails is logged. */
function keeper(storage: V2Storage, run: Run, record: RunRecord, log: Pace['log']): Kept {
  let last: Promise<unknown> = Promise.resolve()
  const next = <T>(work: () => Promise<T>) => {
    const done = last.then(work)
    last = done
    return done
  }
  const save = async () => {
    if (run.dir !== undefined) record.dir = run.dir
    try {
      await saveRecord(storage, record)
      return true
    } catch (e) {
      log(`craft: the record of ${run.id} could not be kept: ${messageOf(e)}`)
      return false
    }
  }
  return { record, keep: () => next(save), drop: () => next(() => discard(storage, run.id, log)) }
}

/** The run's record, stored before its call says it started: a server that dies right after leaves it to be reported. */
async function recorded(storage: V2Storage, run: Run, log: Pace['log']): Promise<Kept> {
  const record: RunRecord = {
    id: run.id,
    tool: run.tool,
    sessionID: run.sessionID,
    directory: run.directory,
    messageID: `msg_${randomUUID().replaceAll('-', '')}`,
    startedAt: run.startedAt,
    pid: process.pid,
    processStart: await startOf(process.pid),
  }
  const kept = keeper(storage, run, record, log)
  run.named = () => void kept.keep()
  await kept.keep()
  return kept
}

/**
 * The rest of a run whose call has returned: its end delivered, its record kept until then. A record that could be given no
 * text would have the next setup call the finished run lost: it is dropped, its text left in the log. It never rejects.
 */
async function finish(ctx: V2Context, storage: V2Storage, run: Run, end: Promise<End>, { record, keep, drop }: Kept, pace: Pace): Promise<void> {
  const message = await endMessage(run, await end)
  Object.assign(record, message)
  const kept = await keep()
  if (!kept) pace.log(message.text)
  if ((await deliver(ctx, storage, record, message, pace)) || kept || (await keep())) return
  await drop()
}

/**
 * Runs one call: to its end where it must wait; else until its run has started, an end before that being the call's own
 * answer, and the rest in the background, its end delivered as a message.
 */
export async function launch(l: Launch): Promise<Answer> {
  const pace = { ...PACE, ...l.pace }
  const run = newRun(l)
  const forget = () => PROCESS.runs.delete(run.id)
  PROCESS.runs.set(run.id, run)
  const held = heldBy(l.signal)
  const storage = await earlyStorage(l)
  const { end, underway } = begin(l, run, held.signal)
  const early = await (storage ? Promise.race([end, underway]) : end)
  if (early === undefined && storage) {
    const kept = await recorded(storage, run, pace.log)
    // One that ended or was interrupted meanwhile is still the call's to answer.
    if (!run.ended && !l.signal.aborted) {
      held.release()
      void finish(l.ctx, storage, run, end, kept, pace).finally(forget)
      return startedAnswer(run)
    }
    await end
    await kept.drop()
  }
  held.release()
  forget()
  const ended = await end
  if ('error' in ended) throw ended.error
  return ended.answer
}
