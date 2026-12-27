// What this plugin keeps for the whole server process on OpenCode 2.x. A reload imports the plugin's modules anew and
// sets it up again before it disposes the old copy, whose runs go on (observed on 2.6.6): a module's own variables would
// start empty there, so what a run outlives its call with sits on `globalThis`, one object for every copy.
import type { BinarySaid } from './host.ts'
import type { Say } from './progress-rpc.ts'

/** One run of a craft tool, from its call to its delivered end (background.ts). */
export interface Run {
  readonly id: string
  readonly tool: string
  readonly sessionID: string
  readonly directory: string
  readonly startedAt: number
  // The latest progress line, '' before the first.
  line: string
  // The run directory, once the binary named it.
  dir?: string
  // Hears that `dir` was named after the call returned.
  named?: () => void
  // What the binary said as it ended (host.ts), once it did.
  said?: BinarySaid
  // Aborted to stop the run and still hear its answer.
  readonly stop: AbortController
  // Its work is over, its answer not delivered yet.
  ended: boolean
}

interface ProcessWide {
  runs: Map<string, Run>
  // Where the newest setup of each directory says progress: a reload disposes the channel a run began with.
  says: Map<string, Say>
  engineSessions: Set<string>
  titles: Map<string, string>
}

const KEY = Symbol.for('craft-rust.opencode.process')
const holder = globalThis as { [KEY]?: ProcessWide | undefined }

export const PROCESS: ProcessWide = holder[KEY] ?? { runs: new Map(), says: new Map(), engineSessions: new Set(), titles: new Map() }
holder[KEY] = PROCESS
