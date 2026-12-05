// One pi tool on a craft binary's run (realm @nick/craft, nodes #499, #504, #616): `bin/craft <kind> run --backend pi`
// through integrations/shared/craft-run.mjs, its progress streamed through `onUpdate` while it runs, its end drawn by
// `renderResult` — the review's verdict, findings and report; the triage's or the audit's end and its answer. In print
// and JSON mode (no UI) the tool answers in plain text only. pi supplies @earendil-works/pi-tui to the extensions it
// loads; the surface used here is pinned in integrations/pi/pi-tui.d.ts.
import { Text } from '@earendil-works/pi-tui'
import { runCraft } from '../shared/craft-run.mjs'
import { answerText, endOf, summaryOf } from '../shared/craft-run-answer.mjs'
import { inToolForm } from '../shared/craft-run-resume.mjs'
import { START, progressLine } from '../shared/craft-run-events.mjs'

/** @typedef {import('../shared/craft-run-events.mjs').Kind} Kind */
/** @typedef {import('../shared/craft-run-events.mjs').Progress} Progress */
/** @typedef {import('../shared/craft-run-answer.mjs').Summary} Summary */
/** @typedef {{ kind?: Kind, progress: Progress, summary: Summary | null, end?: string }} Details  summary: the review's; end: a triage's or an audit's */
/** @typedef {{ content: { type: 'text', text: string }[], details: Details, isError?: boolean }} ToolResult */
/** @typedef {{ cwd: string, hasUI: boolean }} ToolContext */
/** @typedef {{ fg(color: string, text: string): string, bold(text: string): string }} Theme */
/** @typedef {Record<string, unknown>} Params */
/**
 * @typedef {{
 *   name: string, label: string, description: string, promptSnippet: string, parameters: object,
 *   execute(id: string, params: Params, signal: AbortSignal | undefined, onUpdate: ((r: ToolResult) => void) | undefined, ctx: ToolContext): Promise<ToolResult>,
 *   renderResult(result: ToolResult, options: { isPartial: boolean, expanded: boolean }, theme: Theme): Text,
 * }} ToolDefinition
 */
/**
 * @typedef {{ name: string, label: string, description: string, promptSnippet: string, parameters: object,
 *   kind: Kind, flags: (params: Params) => { flags: string[] } | { refused: string } }} RunTool  flags: the binary's flags for the tool's parameters, or why nothing ran
 */

const SHOWN = 8

/** The end's colour. @param {string} end */
const tone = end =>
  (end.startsWith('Approve') || end === 'plan ready') && !end.includes('INCOMPLETE') ? 'success' : end.startsWith('Block') ? 'error' : 'warning'

/** At most eight lines unless expanded, the rest counted. @param {string[]} lines @param {boolean} expanded @param {Theme} theme */
function folded(lines, expanded, theme) {
  const shown = expanded ? lines : lines.slice(0, SHOWN)
  const more = lines.length - shown.length
  return [...shown.map(l => theme.fg('muted', l)), ...(more > 0 ? [theme.fg('dim', `… ${more} more`)] : [])]
}

/** The ended review as lines: verdict, findings (all when expanded), report. @param {Summary} s @param {boolean} expanded @param {Theme} theme */
export function summaryLines(s, expanded, theme) {
  return [
    theme.fg(tone(s.verdict), theme.bold(s.verdict)),
    ...(s.findings.length ? folded(s.findings, expanded, theme) : [theme.fg('muted', 'No findings.')]),
    ...(s.report ? [theme.fg('dim', `report: ${s.report}`)] : []),
  ]
}

/** The ended triage or audit as lines: its end, then its answer (all when expanded). @param {Kind} kind @param {string} end @param {string} answer @param {boolean} expanded @param {Theme} theme */
const endLines = (kind, end, answer, expanded, theme) => [
  theme.fg(tone(end), theme.bold(`craft ${kind}: ${end}`)),
  ...folded(answer.split('\n'), expanded, theme),
]

/** What a run of `kind` answers once it ended. @param {Kind} kind @param {import('../shared/craft-run.mjs').Outcome} outcome @returns {ToolResult} */
function ended(kind, outcome) {
  const content = [{ type: /** @type {const} */ ('text'), text: inToolForm(answerText(outcome, kind), 'pi') }]
  const failed = outcome.result ? {} : { isError: true }
  if (kind !== 'review') return { content, details: { kind, progress: outcome.progress, summary: null, end: endOf(outcome, kind) }, ...failed }
  return { content, details: { progress: outcome.progress, summary: outcome.result ? summaryOf(outcome) : null }, ...failed }
}

/** What a tool answers when it refused its parameters and ran nothing. @param {Kind} kind @param {string} why @returns {ToolResult} */
function refused(kind, why) {
  const text = kind === 'review' ? `## Verdict\n\nINCOMPLETE — ${why}` : why
  const end = kind === 'review' ? {} : { end: 'INCOMPLETE' }
  return { content: [{ type: 'text', text }], details: { kind, progress: START, summary: null, ...end }, isError: true }
}

/** A result as drawn: the ended run's lines, else its progress while partial, else its text. @param {ToolResult} result @param {boolean} isPartial @param {boolean} expanded @param {Theme} theme */
function drawn(result, isPartial, expanded, theme) {
  const details = /** @type {Details | undefined} */ (result.details)
  const text = result.content[0]?.text ?? ''
  if (isPartial) return theme.fg('dim', details ? progressLine(details.progress, details.kind) : text)
  if (details?.summary) return summaryLines(details.summary, expanded, theme).join('\n')
  if (details?.kind && details.end) return endLines(details.kind, details.end, text, expanded, theme).join('\n')
  return theme.fg('dim', text)
}

/** The pi tool that runs `spec.kind` on the binary with the pi backend. @param {RunTool} spec @returns {ToolDefinition} */
export function runTool({ kind, flags, ...shown }) {
  return {
    ...shown,
    async execute(_id, params, signal, onUpdate, ctx) {
      const read = flags(params)
      if ('refused' in read) return refused(kind, read.refused)
      const update =
        ctx.hasUI && onUpdate
          ? (/** @type {Progress} */ progress) =>
              onUpdate({ content: [{ type: 'text', text: progressLine(progress, kind) }], details: { kind, progress, summary: null } })
          : undefined
      const outcome = await runCraft({
        kind,
        backend: 'pi',
        args: read.flags,
        cwd: ctx.cwd,
        ...(signal ? { signal } : {}),
        ...(update ? { onProgress: update } : {}),
      })
      return ended(kind, outcome)
    },
    renderResult(result, { isPartial, expanded }, theme) {
      return new Text(drawn(result, isPartial, expanded, theme), 0, 0)
    },
  }
}
