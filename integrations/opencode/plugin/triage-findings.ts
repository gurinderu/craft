// The triage of findings on OpenCode: `craft triage run --backend opencode --delegate` (realm @nick/craft, nodes #562
// B9, #616), its tasks child sessions of the calling session as the review's are (binary-run.ts). The binary gathers,
// sifts, validates, plans and files the run's record; the tool's arguments are its flags, mirrored by name
// (integrations/shared/craft-run-flags.mjs, which pi's `craft_triage` shares).
import { namedFlags, runOnBinary, type FlagArgs } from './binary-run.ts'
import type { Host, ToolAnswer, ToolCall } from './host.ts'

/** The tool's arguments, each the `craft triage run` flag of its name: craft-run-flags.mjs's TRIAGE_ARGS, listed here
 * so the plugin's tools declare them without loading integrations/shared/. */
export const TRIAGE_ARGS = [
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
] as const

export function runTriageFindings(host: Host, args: FlagArgs, call: ToolCall): Promise<ToolAnswer> {
  return runOnBinary(host, 'triage', call, namedFlags('triage', args))
}
