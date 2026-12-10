// What the 2.x work hook has told a session, on disk (realm @nick/craft, node #290): the binary decides "already said"
// from its own log on disk (~/.craft/hooks.jsonl), so the record of what reached the session must survive an OpenCode
// restart too. One file per session under ~/.craft/said/, named by its id, its lines one per line in the order first
// said. A file is written whole under a temporary name and renamed into place, and never past the size it is read back
// at; files untouched for a day are pruned when a new session's file is first written, as ~/.craft/hook-failed/ is
// (integrations/shared/craft-hook.sh), and a session in use touches its file (work-said.ts), so only an idle one goes.
// The directory, and ~/.craft when this makes it, is private to the user; a file another user owns or may write, or a
// symlink, is not read, for its lines would go into the system text of a request — the path is judged a plain file
// before it is opened (never a link, a FIFO or a device), opened without following a link or waiting, and judged again
// by the descriptor it is then read through. Every failure is silence: the record then lives in
// memory only (#276).
import {
  closeSync,
  constants,
  fstatSync,
  lstatSync,
  lutimesSync,
  mkdirSync,
  openSync,
  readFileSync,
  readdirSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
  type Stats,
} from 'node:fs'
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
  /** Marks the session's file as in use now, so it is not pruned; false when there is no file to mark. */
  touch(session: string): boolean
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
// Where the platform has no uids (Windows), neither the owner nor the mode bits say anything, and only the kind and
// size of the file are asked.
export function trusted(stat: Pick<Stats, 'isFile' | 'size' | 'mode' | 'uid'>, uid: number | null = process.getuid?.() ?? null): boolean {
  const own = uid === null || ((stat.mode & 0o022) === 0 && stat.uid === uid)
  return stat.isFile() && stat.size <= MAX_BYTES && own
}

/**
 * Opening neither follows a link nor waits on a FIFO where the platform can say so (both flags are absent on Windows):
 * the path was judged a plain file before it is opened, and these close the window between the two.
 */
const flags = constants as Partial<typeof constants>
const OPEN = constants.O_RDONLY | (flags.O_NOFOLLOW ?? 0) | (flags.O_NONBLOCK ?? 0)

/** None when there is no file at `file`, null when what is there is not a plain file, else undefined: open it. */
function before(file: string): [] | null | undefined {
  try {
    return lstatSync(file).isFile() ? undefined : null
  } catch (e) {
    const code = (e as NodeJS.ErrnoException).code
    return code === 'ENOENT' || code === 'ENOTDIR' ? [] : null
  }
}

/** The file's lines; none when there is no file, null when there is one that cannot be read or trusted. */
function readLines(file: string): string[] | null {
  const judged = before(file)
  if (judged !== undefined) return judged
  let fd: number
  try {
    fd = openSync(file, OPEN)
  } catch (e) {
    return (e as NodeJS.ErrnoException).code === 'ENOENT' ? [] : null
  }
  try {
    if (!trusted(fstatSync(fd))) return null
    return readFileSync(fd, 'utf8')
      .split('\n')
      .filter(line => line.trim() !== '')
  } catch {
    return null
  } finally {
    quietly(() => closeSync(fd))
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
      if (!file) return false
      try {
        const at = new Date()
        lutimesSync(file, at, at)
        return true
      } catch {
        return false
      }
    },
  }
}
