// When a 2.x session's record on disk may be pruned (realm @nick/craft, node #290). The record matters for as long as
// the binary can still find the session's said line: it decides "already said" from ~/.craft/hooks.jsonl and the one
// copy it rotates to past 256 KiB (cli/bin/craft/src/hook/role/entry.rs), with no time limit (heard.rs). A line older
// than the oldest line of those two files is gone, and the binary will say it again; the oldest line of the older file
// was written when that file was born — the rotation renames it, keeping its birthtime — so its birthtime bounds what
// the log can still hold, at the cost of a stat of each file. A record goes only when it is a day old and its last
// write or touch came before that bound by more than the slack of the hourly touch (work-said.ts): a session in use
// touches its file at most once an hour, so its latest said line may be up to that much newer than the file. With no
// log, nothing holds a record back; where the filesystem reports no birthtime, a long window stands in for the bound.
import { readdirSync, rmSync, statSync, type Stats } from 'node:fs'
import path from 'node:path'

const HOUR_MS = 60 * 60 * 1000
const DAY_MS = 24 * HOUR_MS
/** Twice the hourly touch: a session's said line is at most this much newer than its file's last write or touch. */
const SLACK_MS = 2 * HOUR_MS
/** Where the filesystem reports no birthtime, a record is kept this long. */
const UNKNOWN_MS = 90 * DAY_MS

type StatOf = (file: string) => Pick<Stats, 'birthtimeMs'> | undefined

const statOf: StatOf = file => {
  try {
    return statSync(file)
  } catch {
    return undefined
  }
}

/** The time before which no line of `log` or its rotated copy survives. */
export function logBound(log: string, now: number, stat: StatOf = statOf): number {
  const oldest = stat(`${log}.1`) ?? stat(log)
  if (!oldest) return now
  return oldest.birthtimeMs > 0 ? oldest.birthtimeMs : now - UNKNOWN_MS
}

/** Whether a record last written or touched at `mtimeMs` may go. */
export function prunable(mtimeMs: number, now: number, bound: number): boolean {
  return now - mtimeMs > DAY_MS && mtimeMs + SLACK_MS < bound
}

/** The records in `dir` that may go, each removed on its own; one that cannot be is left. */
export function prune(dir: string, now: number, bound: number): void {
  for (const name of readdirSync(dir)) {
    const file = path.join(dir, name)
    try {
      if (prunable(statSync(file).mtimeMs, now, bound)) rmSync(file, { force: true })
    } catch {
      /* silence */
    }
  }
}
