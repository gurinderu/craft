// The binary's resume line in the form a host's tool takes it — OpenCode's (integrations/opencode/plugin/binary-run.ts)
// and pi's (integrations/pi/run-tool.mjs): a run stopped, left INCOMPLETE or whose record did not land is gone on with
// by the tool called again with `run` (the review: `args` = `--run <dir>`, quoted as its flags are read back), not by
// the shell command the binary prints for a terminal (`craft <kind> run --backend <host> --run '<dir>'`, then each flag
// the resume does not read back from the run — `--models`, `--thinking`, `--concurrency`, `--host-bin` — with its value;
// realm @nick/craft, nodes #855, #856). A triage's or an audit's line with a flag its tool does not take is kept as the
// command, the one way to resume it as it ran.

/** @typedef {import('./craft-run-events.mjs').Kind} Kind */
/** @typedef {'opencode' | 'pi'} Host */

/** The tool each kind of run is called through, per host. @type {Record<Host, Record<Kind, string>>} */
const TOOLS = {
  opencode: { review: 'review', triage: 'triage-findings', audit: 'audit' },
  pi: { review: 'craft_review', triage: 'craft_triage', audit: 'craft_audit' },
}

/** The resume flags a triage's or an audit's tool takes as arguments of their name, per host. @type {Record<Host, string[]>} */
const TAKEN = { opencode: ['models', 'concurrency'], pi: ['models', 'thinking', 'concurrency'] }

/**
 * The binary's resume line on any host this module serves: the review's opens `this command again, `; the host, then
 * the run directory and each flag with its value, each quoted for sh (`'\''` within). A literal, so no pattern is built
 * from an argument; the host it names is compared with the caller's.
 */
const AGAIN =
  /(?:this command again, )?`craft (review|triage|audit) run --backend (opencode|pi) --run ('(?:[^']|'\\'')*')((?: --[a-z][a-z-]* '(?:[^']|'\\'')*')*)`/g

/** One flag and its value quoted for sh, in what follows the run directory. */
const FLAG = / --([a-z][a-z-]*) ('(?:[^']|'\\'')*')/g

/** A word quoted for sh as it reads. @param {string} word */
const unquoted = word => word.slice(1, -1).replaceAll("'\\''", "'")

/**
 * `text` as one word the review's `args` reads back whole (craft-run.mjs flagWords): each run of it between single
 * quotes single-quoted, each single quote double-quoted, the parts adjacent — `/r/it's` is `'/r/it'"'"'s'`.
 * @param {string} text
 */
const argWord = text =>
  text
    .split("'")
    .map(part => `'${part}'`)
    .join(`"'"`)

/** `a`, `a and b`, `a, b and c`. @param {string[]} parts */
const listed = parts => (parts.length < 2 ? parts.join('') : `${parts.slice(0, -1).join(', ')} and ${parts.at(-1) ?? ''}`)

/**
 * The tool call one resume line names, or the line itself when its tool cannot say it.
 * @param {Host} host @param {Kind} kind @param {string} dir @param {[string, string][]} flags @param {string} line
 */
function toolCall(host, kind, dir, flags, line) {
  const tool = TOOLS[host][kind]
  /** @type {[string, string][]} */
  const named = [['run', dir], ...flags]
  if (kind === 'review') {
    const args = named.map(([name, value]) => `--${name} ${argWord(value)}`).join(' ')
    return `the \`${tool}\` tool again with \`args\` set to \`${args}\``
  }
  if (flags.some(([name]) => !TAKEN[host].includes(name))) return line
  const set = named.map(([name, value]) => `\`${name}\` set to \`${value}\``)
  return `the \`${tool}\` tool again with ${listed(set)}${flags.length ? '' : ' alone'}`
}

/** `answer` with each of the binary's resume lines on `host` named as the tool call that does it. @param {string} answer @param {Host} host */
export function inToolForm(answer, host) {
  const told = (/** @type {string} */ line, /** @type {Kind} */ kind, /** @type {string} */ backend, /** @type {string} */ dir, /** @type {string} */ rest) => {
    if (backend !== host) return line
    /** @type {[string, string][]} */
    const flags = [...rest.matchAll(FLAG)].map(m => [m[1] ?? '', unquoted(m[2] ?? "''")])
    return toolCall(host, kind, unquoted(dir), flags, line)
  }
  return answer.replace(AGAIN, told)
}
