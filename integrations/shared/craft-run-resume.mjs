// The binary's resume line in the form a host's tool takes it — OpenCode's (integrations/opencode/plugin/binary-run.ts)
// and pi's (integrations/pi/run-tool.mjs): a run stopped, left INCOMPLETE or whose record did not land is gone on with
// by the tool called again with `run` alone (the review: `args` = `--run <dir>`, quoted as its flags are read back), not
// by the shell command the binary prints for a terminal (`craft <kind> run --backend <host> --run '<dir>'`).

/** @typedef {import('./craft-run-events.mjs').Kind} Kind */
/** @typedef {'opencode' | 'pi'} Host */

/** The tool each kind of run is called through, per host. @type {Record<Host, Record<Kind, string>>} */
const TOOLS = {
  opencode: { review: 'review', triage: 'triage-findings', audit: 'audit' },
  pi: { review: 'craft_review', triage: 'craft_triage', audit: 'craft_audit' },
}

/** The binary's resume line on `host`: the review's opens `this command again, `; the run directory quoted for sh, `'\''` within. @param {Host} host */
const again = host => new RegExp(`(?:this command again, )?\`craft (review|triage|audit) run --backend ${host} --run '((?:[^']|'\\\\'')*)'\``, 'g')

/**
 * `dir` as one word the review's `args` reads back whole (craft-run.mjs flagWords): each run of it between single
 * quotes single-quoted, each single quote double-quoted, the parts adjacent — `/r/it's` is `'/r/it'"'"'s'`.
 * @param {string} dir
 */
const argWord = dir =>
  dir
    .split("'")
    .map(part => `'${part}'`)
    .join(`"'"`)

/** `answer` with each of the binary's resume lines on `host` named as the tool call that does it. @param {string} answer @param {Host} host */
export function inToolForm(answer, host) {
  const tools = TOOLS[host]
  return answer.replace(again(host), (/** @type {string} */ _line, /** @type {Kind} */ kind, /** @type {string} */ quoted) => {
    const dir = quoted.replaceAll("'\\''", "'")
    if (kind === 'review') return `the \`${tools.review}\` tool again with \`args\` set to \`--run ${argWord(dir)}\``
    return `the \`${tools[kind]}\` tool again with \`run\` set to \`${dir}\` alone`
  })
}
