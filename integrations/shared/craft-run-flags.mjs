// A host tool's named arguments as the flags of `craft triage run` or `craft audit run`, each argument the flag of its
// name — OpenCode's `triage-findings` and `audit` tools (integrations/opencode/plugin/binary-run.ts) and pi's
// `craft_triage` and `craft_audit` (integrations/pi/pi-extension.mjs) read them alike (realm @nick/craft, nodes #616,
// #774). The audit's `path` is repeatable, `dimensions` and `recall` (the triage's too) are switches whose "false" is the
// `--no-*` flag, and `recall-degraded` is written `--recall-degraded=<why>`, the one form the binary takes.
import { flagWords } from './craft-run.mjs'

/** The triage's arguments, each the `craft triage run` flag of its name. */
export const TRIAGE_ARGS = Object.freeze([
  'report',
  'pr',
  'base',
  'pr-base',
  'repo',
  'prior-ledger',
  'prior-decisions',
  'recall',
  'recall-degraded',
  'run',
  'models',
  'concurrency',
])

/** The audit's arguments, each the `craft audit run` flag of its name. */
export const AUDIT_ARGS = Object.freeze([
  'path',
  'batch-bytes',
  'lens-agents',
  'cwd',
  'run',
  'models',
  'concurrency',
  'dimensions',
  'prior-decisions',
  'recall',
  'recall-degraded',
])

const ARGS = { triage: TRIAGE_ARGS, audit: AUDIT_ARGS }
const SWITCHES = ['dimensions', 'recall']
const REPEATED = ['path']
const DEGRADED = 'recall-degraded'

/** @typedef {Record<string, unknown>} ToolArgs */
/** @typedef {{ flags: string[] } | { refused: string }} Flags  the flags, or why nothing ran */

/** An argument's value as text: a string as given, a number or boolean as it prints; undefined when absent or not text. @param {unknown} v */
const textOf = v => (typeof v === 'string' ? v : typeof v === 'number' || typeof v === 'boolean' ? String(v) : undefined)

/** A named switch: "false" is its --no-* flag; absent, blank or "true" is none. @param {string} name @param {string | undefined} given @returns {Flags} */
function switchFlag(name, given) {
  const v = given?.trim() ?? ''
  if (v === '' || v === 'true') return { flags: [] }
  if (v === 'false') return { flags: [`--no-${name}`] }
  return { refused: `${name}=${JSON.stringify(given)} refused: not "true" or "false". Nothing ran.` }
}

/** The valued arguments' flags: each given, non-blank one `--<name> <value>`, a repeated one split as a shell splits words. @param {readonly string[]} names @param {ToolArgs} args */
function valued(names, args) {
  return names
    .filter(n => !SWITCHES.includes(n) && n !== DEGRADED)
    .flatMap(name => {
      const value = textOf(args[name])?.trim() ?? ''
      const values = REPEATED.includes(name) ? flagWords(value) : [value]
      return value ? values.flatMap(v => [`--${name}`, v]) : []
    })
}

/** The switches' flags, or the first refusal. @param {readonly string[]} names @param {ToolArgs} args @returns {Flags} */
function switched(names, args) {
  /** @type {string[]} */
  const flags = []
  for (const name of names.filter(n => SWITCHES.includes(n))) {
    const read = switchFlag(name, textOf(args[name]))
    if ('refused' in read) return read
    flags.push(...read.flags)
  }
  return { flags }
}

/** Why the arguments are refused before their values are read: a name that is no flag, a value that is not text, a blank recall-degraded. @param {string} kind @param {readonly string[]} names @param {ToolArgs} args */
function misnamed(kind, names, args) {
  const given = Object.keys(args).filter(k => args[k] !== undefined)
  const unknown = given.filter(k => !names.includes(k))
  if (unknown.length) return `${unknown.map(k => `\`${k}\``).join(', ')} refused: no \`craft ${kind} run\` argument of that name. Nothing ran.`
  const odd = given.find(k => textOf(args[k]) === undefined)
  if (odd) return `\`${odd}\` refused: not text. Nothing ran.`
  const degraded = textOf(args[DEGRADED])
  return degraded?.trim() === '' ? `\`${DEGRADED}\` refused: blank; say why the recall failed, or leave it out. Nothing ran.` : null
}

/**
 * The flags of `craft <kind> run` for a tool's arguments, or why it refused them before the binary ran: an argument
 * that is no flag of the kind (`extra` adds a host's own, pi's `thinking`), a value that is not text, a blank
 * `recall-degraded`, a switch that is not "true" or "false". The valued arguments come first in the order the names list them, then the switches, then
 * `--recall-degraded=<why>` when given.
 * @param {'triage' | 'audit'} kind @param {ToolArgs} args @param {readonly string[]} [extra] @returns {Flags}
 */
export function runFlags(kind, args, extra = []) {
  const names = [...ARGS[kind], ...extra]
  const why = misnamed(kind, names, args)
  if (why) return { refused: why }
  const switches = switched(names, args)
  if ('refused' in switches) return switches
  const degraded = names.includes(DEGRADED) ? textOf(args[DEGRADED]) : undefined
  return { flags: [...valued(names, args), ...switches.flags, ...(degraded === undefined ? [] : [`--${DEGRADED}=${degraded}`])] }
}
