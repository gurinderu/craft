// The binary's resume line in the form the OpenCode tool takes it: a run stopped, left INCOMPLETE or whose record did
// not land is gone on with by the tool called again with `run` alone (the review: `args` = `--run <dir>`), not by the
// shell command the binary prints for a terminal (`craft <kind> run --backend opencode --run '<dir>'`).
import type { Kind } from '../../shared/craft-run-events.mjs'

/** The tool each kind of run is called through. */
const TOOL: Record<Kind, string> = { review: 'review', triage: 'triage-findings', audit: 'audit' }

/** The binary's resume line: the review's opens `this command again, `; the run directory quoted for sh, `'\''` within. */
const AGAIN = /(?:this command again, )?`craft (review|triage|audit) run --backend opencode --run '((?:[^']|'\\'')*)'`/g

const isKind = (k: string): k is Kind => k in TOOL

/** `answer` with each of the binary's resume lines named as the tool call that does it. */
export function inToolForm(answer: string): string {
  return answer.replace(AGAIN, (line: string, kind: string, quoted: string) => {
    if (!isKind(kind)) return line
    if (kind === 'review') return `the \`review\` tool again with \`args\` set to \`--run '${quoted}'\``
    return `the \`${TOOL[kind]}\` tool again with \`run\` set to \`${quoted.replaceAll("'\\''", "'")}\` alone`
  })
}
