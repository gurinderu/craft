// Whether the 2.x work hook may keep its records in ~/.craft/said (realm @nick/craft, node #290). The way to them is
// judged up to the home before every read and write, as OpenSSH's StrictModes judges the way to a key: ~/.craft/said
// and ~/.craft, judged without following them, must be real directories of this user's that no one else may write; the
// home, followed as a home may be reached through a link, must be this user's or root's and writable by no one else.
// Only one who may write a directory can swap what is in it between this judgement and its use, so with every one of
// them this user's alone, no one else can. A ~/.craft or ~/.craft/said whose sole fault is its write bits for others —
// what craft-fetch.sh made with a plain `mkdir -p` before it made ~/.craft private, under a umask of 002 — is made
// private first, as craft-fetch.sh makes it today and as only its owner can; the home is never changed.
import { chmodSync, lstatSync, statSync, type Stats } from 'node:fs'
import path from 'node:path'

/** This user's uid; null where the platform has none (Windows), where neither the owner nor the mode bits say anything. */
export const ownUid = (): number | null => process.getuid?.() ?? null

/** Owned by this user and writable by no one else, or on a platform with no uids, anything. */
export const own = (stat: Pick<Stats, 'mode' | 'uid'>, uid: number | null): boolean => uid === null || ((stat.mode & 0o022) === 0 && stat.uid === uid)

/** A real directory, not a link, this user owns and no one else may write: it may hold the records. */
export function trustedDir(stat: Pick<Stats, 'isDirectory' | 'isSymbolicLink' | 'mode' | 'uid'>, uid: number | null = ownUid()): boolean {
  return stat.isDirectory() && !stat.isSymbolicLink() && own(stat, uid)
}

/** The home above ~/.craft: a directory this user's or root's, writable by no one else; followed, as a home may be a link. */
export function trustedHome(stat: Pick<Stats, 'isDirectory' | 'mode' | 'uid'>, uid: number | null = ownUid()): boolean {
  const owner = uid === null || stat.uid === uid || stat.uid === 0
  return stat.isDirectory() && owner && (uid === null || (stat.mode & 0o022) === 0)
}

/** This user's real directory whose sole fault is that others may write it: its owner may make it private (never where there are no uids). */
export function healable(stat: Pick<Stats, 'isDirectory' | 'isSymbolicLink' | 'mode' | 'uid'>, uid: number | null = ownUid()): boolean {
  return stat.isDirectory() && !stat.isSymbolicLink() && stat.uid === uid && (stat.mode & 0o022) !== 0
}

/** Changes a path's mode; `chmodSync` but where tests refuse it. */
export type Chmod = (file: string, mode: number) => void

/** Whether `dir`, judged without following it, may be trusted; made private first where only its write bits are wrong. */
function judged(dir: string, chmod: Chmod): boolean {
  try {
    const stat = lstatSync(dir)
    if (!healable(stat)) return trustedDir(stat)
    chmod(dir, stat.mode & 0o7755)
    return trustedDir(lstatSync(dir))
  } catch {
    return false
  }
}

function homeJudged(home: string): boolean {
  try {
    return trustedHome(statSync(home))
  } catch {
    return false
  }
}

/** What `dir` is: not there yet, a directory the records may be kept in, or one to leave alone. */
export function dirState(dir: string, chmod: Chmod = chmodSync): 'absent' | 'trusted' | 'untrusted' {
  try {
    lstatSync(dir)
  } catch (e) {
    const code = (e as NodeJS.ErrnoException).code
    return code === 'ENOENT' || code === 'ENOTDIR' ? 'absent' : 'untrusted'
  }
  const craft = path.dirname(dir)
  return judged(dir, chmod) && judged(craft, chmod) && homeJudged(path.dirname(craft)) ? 'trusted' : 'untrusted'
}
