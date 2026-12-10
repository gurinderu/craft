// What the 2.x work hook has told a session, on disk (realm @nick/craft, node #290): the binary decides "already said"
// from its own log on disk (~/.craft/hooks.jsonl), so the record of what reached the session must survive an OpenCode
// restart too. One file per session under ~/.craft/said/, named by its id, its lines one per line in the order first
// said. A file is written whole under a temporary name and renamed into place; files a day old are pruned when a new
// session's file is first written, as ~/.craft/hook-failed/ is (integrations/shared/craft-hook.sh). The directory, and
// ~/.craft when this makes it, is private to the user. Every failure is silence: the record then lives in memory only
// (#276).
import { mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs'
import { randomBytes } from 'node:crypto'
import path from 'node:path'

const DAY_MS = 24 * 60 * 60 * 1000
/** A file past this is not read: the bounded lines of one session never come near it. */
const MAX_BYTES = 64 * 1024
/** OpenCode's session ids (`ses_…`): letters, digits, `_` and `-`. Anything else never becomes a path. */
const ID = /^[A-Za-z0-9_-]{1,128}$/

export interface SaidStore {
  /** The session's lines, in the order written; none when it has no file or it cannot be read. */
  read(session: string): string[]
  /** Replaces the session's file with `lines`. */
  write(session: string, lines: readonly string[]): void
  /** Removes the session's file. */
  remove(session: string): void
}

/** Runs `act`; a throw is silence (#276). */
function quietly(act: () => void): void {
  try {
    act()
  } catch {
    /* silence */
  }
}

function isFile(file: string): boolean {
  try {
    return statSync(file).isFile()
  } catch {
    return false
  }
}

/** The files a day old in `dir`, each removed on its own; one that cannot be is left. */
function prune(dir: string, now: number): void {
  for (const name of readdirSync(dir)) {
    const file = path.join(dir, name)
    quietly(() => {
      if (now - statSync(file).mtimeMs > DAY_MS) rmSync(file, { force: true })
    })
  }
}

/** `lines` as `file`'s whole text, written under a temporary name and renamed into place. */
function replace(file: string, lines: readonly string[]): void {
  const temp = `${file}.${randomBytes(6).toString('hex')}.tmp`
  try {
    writeFileSync(temp, lines.map(line => `${line}\n`).join(''), { mode: 0o600 })
    renameSync(temp, file)
  } catch (e) {
    quietly(() => rmSync(temp, { force: true }))
    throw e
  }
}

export function saidStore(dir: string, now: () => number = Date.now): SaidStore {
  const fileOf = (session: string): string | undefined => (ID.test(session) ? path.join(dir, session) : undefined)
  return {
    read(session) {
      const file = fileOf(session)
      if (!file) return []
      try {
        const stat = statSync(file)
        if (!stat.isFile() || stat.size > MAX_BYTES) return []
        return readFileSync(file, 'utf8')
          .split('\n')
          .filter(line => line.trim() !== '')
      } catch {
        return []
      }
    },
    write(session, lines) {
      const file = fileOf(session)
      if (!file) return
      quietly(() => {
        mkdirSync(dir, { recursive: true, mode: 0o700 })
        if (!isFile(file)) prune(dir, now())
        replace(file, lines)
      })
    },
    remove(session) {
      const file = fileOf(session)
      if (file) quietly(() => rmSync(file, { force: true }))
    },
  }
}
