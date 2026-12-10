// What the work hook has said to each session on 2.x, kept in memory for that session's model requests (realm
// @nick/craft, node #290): the `prompt` hook records the binary's lines here, and the `context` hook puts them in the
// system text of every request of that session as one trailing block — each distinct line once, in the order first
// said, so the block changes only when a line is said for the first time, and the prompt cache misses only then. Nothing
// goes into the human's message: the lines are in no
// transcript and no history, and a compaction does not erase them. A session's lines go when it is deleted; the oldest
// session goes past `SESSIONS`, and a session keeps at most `LINES` distinct lines.

/** Sessions kept at once; the one least recently said to or asked of goes first. */
const SESSIONS = 256
/** Distinct lines kept for one session: the binary's texts are a handful, so this only bounds the unexpected. */
const LINES = 64

export interface WorkSaid {
  /** Records `text`'s lines as said to `session`; a line said before is not kept twice. */
  add(session: string, text: string): void
  /** The session's lines as one block, in the order first said; undefined when it has been told nothing. */
  block(session: string): string | undefined
  /** Forgets the session. */
  drop(session: string): void
}

export function workSaid(sessions = SESSIONS, lines = LINES): WorkSaid {
  const said = new Map<string, Set<string>>()
  /** The session's lines, moved to the newest end of the map so the oldest is the one evicted. */
  const touch = (session: string): Set<string> | undefined => {
    const kept = said.get(session)
    if (kept) {
      said.delete(session)
      said.set(session, kept)
    }
    return kept
  }
  return {
    add(session, text) {
      const fresh = text.split('\n').filter(line => line.trim() !== '')
      if (fresh.length === 0) return
      let kept = touch(session)
      if (!kept) {
        kept = new Set()
        said.set(session, kept)
        for (const oldest of said.keys()) {
          if (said.size <= sessions) break
          said.delete(oldest)
        }
      }
      for (const line of fresh) if (kept.size < lines) kept.add(line)
    },
    block(session) {
      const kept = touch(session)
      return kept ? [...kept].join('\n') : undefined
    },
    drop(session) {
      said.delete(session)
    },
  }
}
