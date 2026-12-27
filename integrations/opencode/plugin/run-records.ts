// The record each background run leaves in OpenCode 2.x's plugin storage (`ctx.storage`, realm @nick/craft, node #1092),
// so that a run whose server went away, and an answer that could not be delivered, are reported once by a later setup of
// the same directory (background.ts). The storage is the plugin's across projects and servers of one user, so a record
// names its directory and the process that owns it.
import type { V2Context, V2Storage } from './opencode-v2.js'
import { startOf } from './process-info.ts'

export interface RunRecord {
  id: string
  tool: string
  sessionID: string
  directory: string
  // The message the end is delivered as: the same id twice adds one message.
  messageID: string
  startedAt: number
  pid: number
  processStart: string
  // The run directory, once the binary named it.
  dir?: string
  // The end's message and its short label, once the run ended.
  text?: string
  title?: string
}

const PREFIX = 'run:'

export const saveRecord = (storage: V2Storage, record: RunRecord): Promise<unknown> => storage.set(PREFIX + record.id, { ...record })

export const dropRecord = (storage: V2Storage, id: string): Promise<unknown> => storage.remove(PREFIX + id)

const isRecord = (value: unknown): value is RunRecord => {
  if (typeof value !== 'object' || value === null) return false
  const v = value as Record<string, unknown>
  return ['id', 'tool', 'sessionID', 'directory', 'messageID'].every(k => typeof v[k] === 'string') && typeof v['pid'] === 'number'
}

/** The record of the run `id` as it is kept now, or undefined when it is there no more. */
export async function keptRecord(storage: V2Storage, id: string): Promise<RunRecord | undefined> {
  const value = await storage.get(PREFIX + id)
  return isRecord(value) ? value : undefined
}

const exists = (pid: number) => {
  try {
    process.kill(pid, 0)
    return true
  } catch (e) {
    // Another user's process is there too.
    return e instanceof Error && 'code' in e && e.code === 'EPERM'
  }
}

/**
 * Whether another process that still runs owns the record: its pid is there, started when the record says. Where either
 * start could not be read it counts as the owner: a lost run reported late is better than a live one reported lost.
 */
async function ownedElsewhere({ pid, processStart }: RunRecord): Promise<boolean> {
  if (pid === process.pid || !exists(pid)) return false
  const start = await startOf(pid)
  return !start || !processStart || start === processStart
}

/** The records of `ctx`'s directory whose run `live` does not know and no other running process owns. */
export async function strayRecords(ctx: V2Context, storage: V2Storage, live: (id: string) => boolean): Promise<RunRecord[]> {
  const stray: RunRecord[] = []
  let after: string | undefined
  do {
    const page = await storage.scan({ prefix: PREFIX, ...(after === undefined ? {} : { after }) })
    for (const { value } of page.entries) {
      if (!isRecord(value) || value.directory !== ctx.location.directory || live(value.id)) continue
      if (!(await ownedElsewhere(value))) stray.push(value)
    }
    after = page.next
  } while (after !== undefined)
  return stray
}
