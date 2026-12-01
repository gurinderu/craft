// The binary's resume line in the form the OpenCode tool takes it: a run stopped, left INCOMPLETE or whose record did
// not land is gone on with by the tool called again with `run` alone (the review: `args` = `--run <dir>`, quoted as its
// flags are read back), not by the
// shell command the binary prints for a terminal (`craft <kind> run --backend opencode --run '<dir>'`).
import type { Kind } from '../../shared/craft-run-events.mjs'

/** The tool each kind of run is called through. */
const TOOL: Record<Kind, string> = { review: 'review', triage: 'triage-findings', audit: 'audit' }

/** The binary's resume line: the review's opens `this command again, `; the run directory quoted for sh, `'\''` within. */
const AGAIN = /(?:this command again, )?`craft (review|triage|audit) run --backend opencode --run '((?:[^']|'\\'')*)'`/g

const isKind = (k: string): k is Kind => k in TOOL

/**
 * `dir` as one word the review's `args` reads back whole (craft-run.mjs flagWords): each run of it between single
 * quotes single-quoted, each single quote double-quoted, the parts adjacent — `/r/it's` is `'/r/it'"'"'s'`.
 */
const argWord = (dir: string) =>
  dir
    .split("'")
    .map(part => `'${part}'`)
    .join(`"'"`)

/** `answer` with each of the binary's resume lines named as the tool call that does it. */
export function inToolForm(answer: string): string {
  return answer.replace(AGAIN, (line: string, kind: string, quoted: string) => {
    if (!isKind(kind)) return line
    const dir = quoted.replaceAll("'\\''", "'")
    if (kind === 'review') return `the \`review\` tool again with \`args\` set to \`--run ${argWord(dir)}\``
    return `the \`${TOOL[kind]}\` tool again with \`run\` set to \`${dir}\` alone`
  })
}
