// Child sessions that nest under the caller without waking it (realm @nick/craft, node #1092). OpenCode 2.x sends the
// parent a `<background-result kind="subagent">` each time a child goes idle, and offers no option against it: not
// archiving, and no parent set later (`session.update` takes none). It sends none for a child whose metadata carries
// the mark its own Code Mode puts on the agents a script awaits, which the plugin's `session.create` accepts with an id
// of the caller's choice. The mark is OpenCode's internal one: seen quiet on 2.5.1, 2.6.3 and 2.6.6, not yet on 2.4.3.
// Everything else of such a child is a child's: its parent, the rules it inherits, its place in the TUI, a permission
// question of its shown in the caller's prompt. After a restart the server does not run it on (seen on 2.6.6).
import { randomUUID } from 'node:crypto'

const SINCE = [2, 5, 1] as const

/** Whether this OpenCode version keeps a marked child quiet; one that reads as no version does not. */
export function keepsChildrenQuiet(version: string | undefined): boolean {
  const parts = /^(\d+)\.(\d+)\.(\d+)/
    .exec(version ?? '')
    ?.slice(1)
    .map(Number)
  if (!parts) return false
  const at = SINCE.findIndex((n, i) => parts[i] !== n)
  return at < 0 || (parts[at] ?? 0) > (SINCE[at] ?? 0)
}

/** What `session.create` is given beside the parent for a child that does not wake it. */
export function quietChild(): { id: string; metadata: Record<string, unknown> } {
  const id = `ses_${randomUUID().replaceAll('-', '')}`
  return { id, metadata: { codemodeAgent: { childID: id, structured: false, kind: 'agent' } } }
}
