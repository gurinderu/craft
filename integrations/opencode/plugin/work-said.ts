// What the work hook has said to each session on 2.x, for that session's model requests (realm @nick/craft, node #290):
// the `prompt` hook records the binary's lines here, and the `context` hook puts them in the system text of every request
// of that session as one trailing block — each distinct line once, in the order first said, so the block changes only
// when a line is said for the first time, and the prompt cache misses only then. Nothing goes into the human's message:
// the lines are in no transcript and no history, and a compaction does not erase them. The record is kept on disk too
// (work-said-disk.ts), so a restarted OpenCode keeps telling a session what the binary will not say again; the memory
// map is a cache in front of it, read from the store the first time a session is asked of. A line said once — the
// plugin's own word that the binary could not be fetched — goes to the session's next request only, in memory, never
// into the block or the store. A session's lines go when it is deleted; the oldest session goes from memory past
// `SESSIONS`, and a session keeps at most `LINES` distinct lines.
import type { SaidStore } from './work-said-disk.ts'

/** Sessions kept at once; the one least recently said to or asked of goes first. */
const SESSIONS = 256
/** Distinct lines kept for one session: the binary's texts are a handful, so this only bounds the unexpected. */
const LINES = 64

export interface WorkSaid {
  /** Records `text`'s lines as said to `session`; a line said before is not kept twice. */
  add(session: string, text: string): void
  /** The session's lines as one block, in the order first said; undefined when it has been told nothing. */
  block(session: string): string | undefined
  /** Keeps `text` for the session's next request only. */
  once(session: string, text: string): void
  /** The session's one-shot text, once: taken, it is gone. */
  takeOnce(session: string): string | undefined
  /** Forgets the session, its file too. */
  drop(session: string): void
}

const NO_STORE: SaidStore = { read: () => [], write: () => undefined, remove: () => undefined }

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

export function workSaid(store: SaidStore = NO_STORE, sessions = SESSIONS, lines = LINES): WorkSaid {
  const said = new Map<string, Set<string>>()
  // Sessions the store was asked of and had nothing for: not asked again, and never evicting a told session.
  const untold = new Map<string, true>()
  const pending = new Map<string, string>()
  /** Adds `fresh` to `kept` up to the bound; answers whether any was new. */
  const keep = (kept: Set<string>, fresh: readonly string[]): boolean => {
    const before = kept.size
    for (const line of fresh) if (kept.size < lines) kept.add(line)
    return kept.size !== before
  }
  /** The session's lines from memory, else from the store; undefined when it was told nothing. */
  const told = (session: string): Set<string> | undefined => {
    const kept = said.get(session)
    if (kept || untold.has(session)) return kept
    const read = new Set<string>()
    keep(read, store.read(session))
    if (read.size > 0) return read
    newest(untold, session, true, sessions)
    return undefined
  }
  /** Keeps the session's lines at the newest end of memory, so the oldest is evicted. */
  const hold = (session: string, kept: Set<string>): Set<string> => {
    untold.delete(session)
    newest(said, session, kept, sessions)
    return kept
  }
  return {
    add(session, text) {
      const fresh = linesOf(text)
      if (fresh.length === 0) return
      const kept = hold(session, told(session) ?? new Set())
      if (keep(kept, fresh)) store.write(session, [...kept])
    },
    block(session) {
      const kept = told(session)
      return kept ? [...hold(session, kept)].join('\n') : undefined
    },
    once(session, text) {
      const fresh = linesOf(text)
      if (fresh.length > 0) newest(pending, session, fresh.join('\n'), sessions)
    },
    takeOnce(session) {
      const text = pending.get(session)
      pending.delete(session)
      return text
    },
    drop(session) {
      said.delete(session)
      untold.delete(session)
      pending.delete(session)
      store.remove(session)
    },
  }
}
