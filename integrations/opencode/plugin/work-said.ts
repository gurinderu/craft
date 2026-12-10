// What the work hook has said to each session on 2.x, for that session's model requests (realm @nick/craft, node #290):
// the `prompt` hook records the binary's lines here, and the `context` hook puts them in the system text of every request
// of that session as one trailing block — each distinct line once, in the order first said, so the block changes only
// when a line is said for the first time, and the prompt cache misses only then. Nothing goes into the human's message:
// the lines are in no transcript and no history, and a compaction does not erase them. The record is kept on disk too
// (work-said-disk.ts), so a restarted OpenCode keeps telling a session what the binary will not say again; the memory
// map is a cache in front of it, read from the store the first time a session is asked of. A session whose file could
// not be read is told from memory, its file never overwritten, and the file is read again on the session's next use:
// once it reads — or is gone — what it holds and what memory holds are joined and written. A told session touches its
// file at most once an hour, so pruning takes only the files of idle sessions, and a touch that finds the file pruned
// writes it again. A line said once — the plugin's own word that the binary could not be fetched — goes to the session's
// next request only, in memory, never into the block or the store. A session's lines go when it is deleted; the oldest session goes from memory past
// `SESSIONS`, and a session keeps at most `LINES` distinct lines.
import { MAX_BYTES, type SaidStore } from './work-said-disk.ts'

/** Sessions kept at once; the one least recently said to or asked of goes first. */
const SESSIONS = 256
/** Distinct lines kept for one session: the binary's texts are a handful, so this only bounds the unexpected. */
const LINES = 64
/** How often a told session's file is touched while the session is in use. */
const TOUCH_MS = 60 * 60 * 1000

export interface WorkSaid {
  /** Records `text`'s lines as said to `session`; a line said before is not kept twice. */
  add(session: string, text: string): void
  /** The session's lines as one block, in the order first said; undefined when it has been told nothing. */
  block(session: string): string | undefined
  /** Keeps `text` for the session's next request only, beside any one-shot line already waiting. */
  once(session: string, text: string): void
  /** The session's one-shot text, once: taken, it is gone. */
  takeOnce(session: string): string | undefined
  /** Forgets the session, its file too. */
  drop(session: string): void
}

const NO_STORE: SaidStore = { read: () => [], write: () => undefined, remove: () => undefined, touch: () => true }

const linesOf = (text: string): string[] => text.split('\n').filter(line => line.trim() !== '')

/** Inserts `key` at the newest end of `map`, dropping the oldest past `bound`. */
function newest<V>(map: Map<string, V>, key: string, value: V, bound: number): void {
  map.delete(key)
  map.set(key, value)
  for (const oldest of map.keys()) {
    if (map.size <= bound) break
    map.delete(oldest)
  }
}

/** The bytes `kept` takes in its file, a newline after each line. */
const sizeOf = (kept: Iterable<string>): number => {
  let bytes = 0
  for (const line of kept) bytes += Buffer.byteLength(line) + 1
  return bytes
}

/**
 * A file's lines joined with memory's: memory's keep their room, the file's fill only what the bounds leave, and the
 * file's, said first, lead.
 */
function joinLines(file: readonly string[], mine: ReadonlySet<string>, lines: number, bytes: number): Set<string> {
  const out = new Set<string>()
  let room = lines - mine.size
  let size = bytes - sizeOf(mine)
  for (const line of file) {
    const more = Buffer.byteLength(line) + 1
    if (mine.has(line)) out.add(line)
    else if (!out.has(line) && room > 0 && more <= size) {
      out.add(line)
      room--
      size -= more
    }
  }
  for (const line of mine) out.add(line)
  return out
}

/** A session's lines, and whether they are known to be what its file may hold: false while the file cannot be read. */
type Told = { lines: Set<string>; stored: boolean }

export function workSaid(store: SaidStore = NO_STORE, sessions = SESSIONS, lines = LINES, bytes = MAX_BYTES, now = Date.now): WorkSaid {
  const said = new Map<string, Told>()
  // Sessions whose file was read and held nothing: not asked again, and never evicting a told session.
  const untold = new Map<string, true>()
  const touched = new Map<string, number>()
  const pending = new Map<string, string>()
  /** Adds `fresh` to `kept` within the bounds; answers whether any was new. */
  const keep = (kept: Set<string>, fresh: readonly string[]): boolean => {
    const before = kept.size
    let size = sizeOf(kept)
    for (const line of fresh) {
      const more = kept.has(line) ? 0 : Buffer.byteLength(line) + 1
      if (kept.size >= lines || size + more > bytes) continue
      kept.add(line)
      size += more
    }
    return kept.size !== before
  }
  /**
   * Joins the session's file into `told` when it can be read, and writes the file again when memory holds a line it
   * lacks; a file that still cannot be read leaves `told` as it was.
   */
  const join = (session: string, told: Told): void => {
    const file = store.read(session)
    if (file === null) return
    told.stored = true
    const had = new Set(file)
    told.lines = joinLines(file, told.lines, lines, bytes)
    if ([...told.lines].some(line => !had.has(line))) store.write(session, [...told.lines])
  }
  /** Keeps the session's lines at the newest end of memory, so the oldest is evicted. */
  const hold = (session: string, told: Told): void => {
    untold.delete(session)
    newest(said, session, told, sessions)
  }
  /** The session's lines from memory, else from its file; held in memory only once they are some. */
  const load = (session: string): Told => {
    const kept = said.get(session)
    if (kept) {
      if (!kept.stored) join(session, kept)
      return kept
    }
    if (untold.has(session)) return { lines: new Set(), stored: true }
    const told: Told = { lines: new Set(), stored: false }
    join(session, told)
    if (told.lines.size > 0) hold(session, told)
    else if (told.stored) newest(untold, session, true, sessions)
    return told
  }
  /** Marks the session's file in use, at most once per `TOUCH_MS`; a file pruned meanwhile is written again. */
  const touch = (session: string, told: Told): void => {
    const at = now()
    if (!told.stored || at - (touched.get(session) ?? -Infinity) < TOUCH_MS) return
    newest(touched, session, at, sessions)
    if (!store.touch(session)) store.write(session, [...told.lines])
  }
  return {
    add(session, text) {
      const fresh = linesOf(text)
      if (fresh.length === 0) return
      const told = load(session)
      const grew = keep(told.lines, fresh)
      hold(session, told)
      if (grew && told.stored) store.write(session, [...told.lines])
    },
    block(session) {
      const told = load(session)
      if (told.lines.size === 0) return undefined
      touch(session, told)
      hold(session, told)
      return [...told.lines].join('\n')
    },
    once(session, text) {
      const fresh = linesOf(text)
      if (fresh.length === 0) return
      // A second one-shot line before the next request joins the first, each line once.
      const joined = new Set([...linesOf(pending.get(session) ?? ''), ...fresh])
      newest(pending, session, [...joined].join('\n'), sessions)
    },
    takeOnce(session) {
      const text = pending.get(session)
      pending.delete(session)
      return text
    },
    drop(session) {
      said.delete(session)
      untold.delete(session)
      touched.delete(session)
      pending.delete(session)
      store.remove(session)
    },
  }
}
