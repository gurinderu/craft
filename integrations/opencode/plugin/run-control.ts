// What the `craft-run` tool (tools.ts) says on OpenCode 2.x: the state of this server's craft runs, and a stop of one. A run in the background
// outlives the turn that started it, so interrupting the session no longer stops it (background.ts).
import { PROCESS, type Run } from './process-wide.ts'
import { age } from './progress-rpc.ts'

/** A run's state: how far it got, or that it ended and its answer is still on its way (run-delivery.ts tries more than once). */
function stateOf(run: Run): string {
  if (run.ended) return `- ${run.id} — ended; its answer is still being put into session ${run.sessionID}`
  return [
    `- ${run.id} — ${run.line || `craft ${run.tool}: starting`}`,
    `  ${age(Date.now() - run.startedAt)} so far; run directory: ${run.dir ?? 'not named yet'}; session ${run.sessionID}${run.stop.signal.aborted ? '; asked to stop, its end not in yet' : ''}`,
  ].join('\n')
}

const listed = (runs: readonly Run[]) => runs.map(stateOf).join('\n')

const known = () => [...PROCESS.runs.values()]
const going = () => known().filter(r => !r.ended)

const NONE =
  "No craft run is going in this OpenCode server. An ended run's answer comes as a message in the session that started it; one that could not be put there is in the server's log, and is tried again the next time the project is used."

function status(id: string | undefined): string {
  const all = known()
  if (id === undefined) return all.length ? listed(all) : NONE
  const run = all.find(r => r.id === id)
  const runs = going()
  return run ? stateOf(run) : `${id} is not going.\n${runs.length ? `Going now:\n${listed(runs)}` : NONE}`
}

/** The run a stop means: the one named, else the calling session's only one. */
function meant(id: string | undefined, sessionID: string | undefined): Run | undefined {
  if (id !== undefined) return going().find(r => r.id === id)
  const own = going().filter(r => r.sessionID === sessionID)
  return own.length === 1 ? own[0] : undefined
}

function stop(id: string | undefined, sessionID: string | undefined): string {
  const run = meant(id, sessionID)
  if (run) {
    run.stop.abort()
    return `${run.id} is being stopped: its tasks are interrupted and the binary files what it has. Its end, with how to go on with it, arrives as its answer in the session that started it.`
  }
  const runs = going()
  if (!runs.length) return known().length ? `Nothing was stopped: no run is going.\n${listed(known())}` : NONE
  return `Nothing was stopped: ${id === undefined ? 'name one run by its `id`' : `${id} is not going`}. Going now:\n${listed(runs)}`
}

/** What `craft-run` answers a call of `sessionID` with; a blank `id` is none, as in the sibling tools' arguments. */
export function controlRuns(action: string | undefined, id: string | undefined, sessionID: string | undefined): string {
  const named = id?.trim() || undefined
  if (action === 'status') return status(named)
  return action === 'stop' ? stop(named, sessionID) : 'Nothing was done: `action` is `status` or `stop`.'
}
