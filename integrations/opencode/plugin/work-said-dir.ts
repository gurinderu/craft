// Whether the 2.x work hook may keep its records in ~/.craft/said (realm @nick/craft, node #290). The way to them is
// judged up to the home before every read and write, as OpenSSH's StrictModes judges the way to a key: ~/.craft/said
// and ~/.craft, judged without following them, must be real directories of this user's that no one else may write; the
// home, followed as a home may be reached through a link, must be this user's or root's and writable by no one else.
// Only one who may write a directory can swap what is in it between this judgement and its use, so with every one of
// them this user's alone, no one else can. They are judged from the top down, each only once the one above it stands,
// so nothing is changed below a directory someone else may write. A ~/.craft or ~/.craft/said whose sole fault is its
// write bits for others — what craft-fetch.sh made with a plain `mkdir -p` before it made a new ~/.craft 0700, under a
// umask of 002 — has those bits dropped (0775 becomes 0755), as only its owner can: it is opened without following a
// link, judged again by that descriptor and changed through it, so nothing swapped in after its judgement is changed.
// The home is never changed.
import { closeSync, constants, fchmodSync, fstatSync, lstatSync, openSync, statSync, type Stats } from 'node:fs'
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

/** Changes the mode of an open directory; `fchmodSync` but where tests refuse it. */
export type Chmod = (fd: number, mode: number) => void

const flags = constants as Partial<typeof constants>
/** A directory, never through a link (both flags are absent on Windows, which never heals: it has no uids). */
const OPEN_DIR = constants.O_RDONLY | (flags.O_DIRECTORY ?? 0) | (flags.O_NOFOLLOW ?? 0)

/** Drops the write bits for others of the directory at `dir`, judged again by the descriptor it is changed through. */
function heal(dir: string, chmod: Chmod): void {
  const fd = openSync(dir, OPEN_DIR)
  try {
    const stat = fstatSync(fd)
    if (healable(stat)) chmod(fd, stat.mode & 0o7755)
  } finally {
    closeSync(fd)
  }
}

/** Whether `dir`, judged without following it, may be trusted; healed first where only its write bits are wrong. */
function judged(dir: string, chmod: Chmod): boolean {
  try {
    const stat = lstatSync(dir)
    if (!healable(stat)) return trustedDir(stat)
    heal(dir, chmod)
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
export function dirState(dir: string, chmod: Chmod = fchmodSync): 'absent' | 'trusted' | 'untrusted' {
  try {
    lstatSync(dir)
  } catch (e) {
    const code = (e as NodeJS.ErrnoException).code
    return code === 'ENOENT' || code === 'ENOTDIR' ? 'absent' : 'untrusted'
  }
  const craft = path.dirname(dir)
  // From the top down: each is judged, and healed, only once the one above it stands.
  return homeJudged(path.dirname(craft)) && judged(craft, chmod) && judged(dir, chmod) ? 'trusted' : 'untrusted'
}
