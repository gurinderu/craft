// What the 2.x work hook has told a session, on disk (realm @nick/craft, node #290): the binary decides "already said"
// from its own log on disk (~/.craft/hooks.jsonl), so the record of what reached the session must survive an OpenCode
// restart too. One file per session under ~/.craft/said/, named by its id, its lines one per line in the order first
// said. A file is written whole under a temporary name and renamed into place, and never past the size it is read back
// at; files untouched for a day are pruned when a new session's file is first written, as ~/.craft/hook-failed/ is
// (integrations/shared/craft-hook.sh), and a session in use touches its file (work-said.ts), so only an idle one goes.
// The directory, and ~/.craft when this makes it, is private to the user; a file another user owns or may write is not
// read, for its lines would go into the system text of a request. Every failure is silence: the record then lives in
// memory only (#276).
import { mkdirSync, readFileSync, readdirSync, renameSync, rmSync, statSync, utimesSync, writeFileSync, type Stats } from 'node:fs'
import { randomBytes } from 'node:crypto'
import path from 'node:path'

const DAY_MS = 24 * 60 * 60 * 1000
/** A file past this is neither written nor read; work-said.ts keeps a session's lines within it. */
export const MAX_BYTES = 64 * 1024
/** OpenCode's session ids (`ses_…`): letters, digits, `_` and `-`. Anything else never becomes a path. */
const ID = /^[A-Za-z0-9_-]{1,128}$/

export interface SaidStore {
  /** The session's lines, in the order written; none when it has no file, null when its file cannot be read. */
  read(session: string): string[] | null
  /** Replaces the session's file with `lines`. */
  write(session: string, lines: readonly string[]): void
  /** Removes the session's file. */
  remove(session: string): void
  /** Marks the session's file as in use now, so it is not pruned. */
  touch(session: string): void
}

/** Runs `act`; a throw is silence (#276). */
function quietly(act: () => void): void {
  try {
    act()
  } catch {
    /* silence */
  }
}

/** A file this user owns and no one else may write: what it says may enter a request's system text. */
// `uid` is this user's, null where the platform has none (Windows): the owner is then not asked.
export function trusted(stat: Pick<Stats, 'isFile' | 'size' | 'mode' | 'uid'>, uid: number | null = process.getuid?.() ?? null): boolean {
  return stat.isFile() && stat.size <= MAX_BYTES && (stat.mode & 0o022) === 0 && (uid === null || stat.uid === uid)
}

/** The file's lines; none when there is no file, null when there is one that cannot be read or trusted. */
function readLines(file: string): string[] | null {
  let stat: Stats
  try {
    stat = statSync(file)
  } catch (e) {
    const code = (e as NodeJS.ErrnoException).code
    return code === 'ENOENT' || code === 'ENOTDIR' ? [] : null
  }
  if (!trusted(stat)) return null
  try {
    return readFileSync(file, 'utf8')
      .split('\n')
      .filter(line => line.trim() !== '')
  } catch {
    return null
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

/** `lines` as `file`'s whole text, written under a temporary name and renamed into place; never past `MAX_BYTES`. */
function replace(file: string, lines: readonly string[]): void {
  const text = lines.map(line => `${line}\n`).join('')
  if (Buffer.byteLength(text) > MAX_BYTES) return
  const temp = `${file}.${randomBytes(6).toString('hex')}.tmp`
  try {
    writeFileSync(temp, text, { mode: 0o600 })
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
      return file ? readLines(file) : null
    },
    write(session, lines) {
      const file = fileOf(session)
      if (!file) return
      quietly(() => {
        mkdirSync(dir, { recursive: true, mode: 0o700 })
        if (!isFile(file)) quietly(() => prune(dir, now()))
        replace(file, lines)
      })
    },
    remove(session) {
      const file = fileOf(session)
      if (file) quietly(() => rmSync(file, { force: true }))
    },
    touch(session) {
      const file = fileOf(session)
      const at = new Date()
      if (file) quietly(() => utimesSync(file, at, at))
    },
  }
}
