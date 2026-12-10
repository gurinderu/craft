// What the 2.x work hook has told a session, on disk (realm @nick/craft, node #290): the binary decides "already said"
// from its own log on disk (~/.craft/hooks.jsonl), so the record of what reached the session must survive an OpenCode
// restart too. One file per session under ~/.craft/said/, named by its id, its lines one per line in the order first
// said. A file is written whole under a temporary name and renamed into place, and never past the size it is read back
// at; when a new session's file is first written, the records the binary's log no longer backs are pruned
// (work-said-prune.ts), and a session in use touches its file (work-said.ts). The directory, and ~/.craft when this
// makes it, is private to the user, and the way to it is judged before every read and write (work-said-dir.ts): a
// ~/.craft or ~/.craft/said an older craft left writable by others is made private, and a directory that cannot be
// trusted is left alone — said once, on stderr and to the session it was met in, so the model can tell the user. A
// file another user owns or may write, or a symlink, is not read either, for its lines would go into the system text of
// a request — the path is judged a plain file before it is opened (never a link, a FIFO or a device), opened without
// following a link or waiting, and judged again by the descriptor it is then read through. Every other failure is
// silence: the record then lives in memory only (#276).
import {
  closeSync,
  fchmodSync,
  constants,
  fstatSync,
  lstatSync,
  lutimesSync,
  mkdirSync,
  openSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
  writeFileSync,
  type Stats,
} from 'node:fs'
import { randomBytes } from 'node:crypto'
import path from 'node:path'
import { dirState, own, ownUid, type Chmod } from './work-said-dir.ts'
import { logBound, prune } from './work-said-prune.ts'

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
export function trusted(stat: Pick<Stats, 'isFile' | 'size' | 'mode' | 'uid'>, uid: number | null = ownUid()): boolean {
  return stat.isFile() && stat.size <= MAX_BYTES && own(stat, uid)
}

/**
 * Opening neither follows a link nor waits on a FIFO where the platform can say so: the path was judged a plain file
 * before it is opened, and these close the window between the two. Windows has neither flag, so there that window stays
 * open: a link swapped in between the judgement and the open is followed.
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

/**
 * The records of each session under `dir`. `bound` is the time before which the binary's log holds no line
 * (work-said-prune.ts): by default, read from ~/.craft/hooks.jsonl beside `dir`. `say` hears, once, that the directory
 * is left alone.
 */
export function saidStore(
  dir: string,
  now: () => number = Date.now,
  bound: () => number = () => logBound(path.join(path.dirname(dir), 'hooks.jsonl'), now()),
  say: (line: string, session: string) => void = line => {
    console.error(line)
  },
  chmod: Chmod = fchmodSync,
): SaidStore {
  const fileOf = (session: string): string | undefined => (ID.test(session) ? path.join(dir, session) : undefined)
  let told = false
  /**
   * The directory's state for `session`'s use, said once — to that session — when it is left alone; not by a `quiet`
   * use, such as removing a session that is going away, which would spend the line on a session no one reads.
   */
  const state = (session: string, quiet = false): ReturnType<typeof dirState> => {
    const judged = dirState(dir, chmod)
    if (judged === 'untrusted' && !told && !quiet) {
      told = true
      quietly(() => {
        say(
          `craft: tell the user: what craft told this OpenCode session is kept in memory only, not in ${dir}: it or ~/.craft ` +
            "is a link, another user's, or could not be made private, or the home is not this user's or root's or others may write it; " +
            'a restart of OpenCode forgets it.',
          session,
        )
      })
    }
    return judged
  }
  /** The session's file, where its id may be a path and the directory may be trusted with it. */
  const inTrusted = (session: string, quiet = false): string | undefined => {
    const file = fileOf(session)
    return file && state(session, quiet) === 'trusted' ? file : undefined
  }
  return {
    read(session) {
      const file = fileOf(session)
      if (!file) return null
      const judged = state(session)
      if (judged === 'absent') return []
      return judged === 'trusted' ? readLines(file) : null
    },
    write(session, lines) {
      if (!fileOf(session)) return
      quietly(() => {
        mkdirSync(dir, { recursive: true, mode: 0o700 })
        const file = inTrusted(session)
        if (!file) return
        if (!isFile(file)) quietly(() => prune(dir, now(), bound()))
        replace(file, lines)
      })
    },
    remove(session) {
      const file = inTrusted(session, true)
      if (file) quietly(() => rmSync(file, { force: true }))
    },
    touch(session) {
      const file = inTrusted(session)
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
