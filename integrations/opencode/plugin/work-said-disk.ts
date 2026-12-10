// What the 2.x work hook has told a session, on disk (realm @nick/craft, node #290): the binary decides "already said"
// from its own log on disk (~/.craft/hooks.jsonl), so the record of what reached the session must survive an OpenCode
// restart too. One file per session under ~/.craft/said/, named by its id, its lines one per line in the order first
// said. A file is written whole under a temporary name and renamed into place, and never past the size it is read back
// at; when a new session's file is first written, the records the binary's log no longer backs are pruned
// (work-said-prune.ts), and a session in use touches its file (work-said.ts). The directory, and ~/.craft when this
// makes it, is private to the user, and the directory, ~/.craft and the home are judged before every read and write,
// as OpenSSH's StrictModes judges the way to a key up to the home: the two of craft's own must be real directories of
// this user's, the home this user's or root's, and none writable by anyone else, so no one else can swap the directory
// between the judgement and its use. A directory left alone is said once on stderr, which OpenCode's log takes. A file another user owns or may write, or a symlink, is not read either, for
// its lines would go into the system text of a request — the path is judged a plain file before it is opened (never a
// link, a FIFO or a device), opened without following a link or waiting, and judged again by the descriptor it is then
// read through. Every failure is silence: the record then lives in memory only (#276).
import {
  closeSync,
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

/** This user's uid; null where the platform has none (Windows), where neither the owner nor the mode bits say anything. */
const ownUid = (): number | null => process.getuid?.() ?? null

/** Owned by this user and writable by no one else, or on a platform with no uids, anything. */
const own = (stat: Pick<Stats, 'mode' | 'uid'>, uid: number | null): boolean => uid === null || ((stat.mode & 0o022) === 0 && stat.uid === uid)

/** A file this user owns and no one else may write: what it says may enter a request's system text. */
export function trusted(stat: Pick<Stats, 'isFile' | 'size' | 'mode' | 'uid'>, uid: number | null = ownUid()): boolean {
  return stat.isFile() && stat.size <= MAX_BYTES && own(stat, uid)
}

/** A real directory, not a link, this user owns and no one else may write: it may hold the records. */
export function trustedDir(stat: Pick<Stats, 'isDirectory' | 'isSymbolicLink' | 'mode' | 'uid'>, uid: number | null = ownUid()): boolean {
  return stat.isDirectory() && !stat.isSymbolicLink() && own(stat, uid)
}

/** Whether the directory at `dir`, judged without following it, may be trusted. */
function judged(dir: string): boolean {
  try {
    return trustedDir(lstatSync(dir))
  } catch {
    return false
  }
}

/** The home above ~/.craft: a directory this user's or root's, writable by no one else; followed, as a home may be a link. */
export function trustedHome(stat: Pick<Stats, 'isDirectory' | 'mode' | 'uid'>, uid: number | null = ownUid()): boolean {
  const owner = uid === null || stat.uid === uid || stat.uid === 0
  return stat.isDirectory() && owner && (uid === null || (stat.mode & 0o022) === 0)
}

function homeJudged(home: string): boolean {
  try {
    return trustedHome(statSync(home))
  } catch {
    return false
  }
}

/**
 * What `dir` is: not there yet, a directory the records may be kept in, or one to leave alone. Its parent and the home
 * above are judged as well: only one who may write a directory can swap what is in it between this judgement and its
 * use, so every one of them must be this user's alone for the judgement to hold.
 */
function dirState(dir: string): 'absent' | 'trusted' | 'untrusted' {
  try {
    lstatSync(dir)
  } catch (e) {
    const code = (e as NodeJS.ErrnoException).code
    return code === 'ENOENT' || code === 'ENOTDIR' ? 'absent' : 'untrusted'
  }
  const craft = path.dirname(dir)
  return judged(dir) && judged(craft) && homeJudged(path.dirname(craft)) ? 'trusted' : 'untrusted'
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
  say: (line: string) => void = line => {
    console.error(line)
  },
): SaidStore {
  const fileOf = (session: string): string | undefined => (ID.test(session) ? path.join(dir, session) : undefined)
  let told = false
  /** The directory's state, said once when it is left alone. */
  const state = (): ReturnType<typeof dirState> => {
    const judged = dirState(dir)
    if (judged === 'untrusted' && !told) {
      told = true
      quietly(() => {
        say(
          `craft: ${dir} is not kept on disk: it, ~/.craft or the home is a link, not this user's, or writable by others; ` +
            "what craft's work hook told each session lives in memory only, so a restart of OpenCode forgets it (chmod go-w makes it private).",
        )
      })
    }
    return judged
  }
  /** The session's file, where its id may be a path and the directory may be trusted with it. */
  const inTrusted = (session: string): string | undefined => {
    const file = fileOf(session)
    return file && state() === 'trusted' ? file : undefined
  }
  return {
    read(session) {
      const file = fileOf(session)
      if (!file) return null
      const judged = state()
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
      const file = inTrusted(session)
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
