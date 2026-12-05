// The audit of a whole project on OpenCode: `craft audit run --backend opencode --delegate` (realm @nick/craft, nodes
// #562 B9, #588, #592), its tasks child sessions of the calling session as the review's are (binary-run.ts). The binary
// scouts, batches, judges, verifies, writes the report and files the run's record; the tool's arguments are its flags,
// mirrored by name, `path` repeatable, and `dimensions` "false" its `--no-dimensions` (realm @nick/craft, node #774) —
// read by integrations/shared/craft-run-flags.mjs, which pi's `craft_audit` shares.
import { namedFlags, runOnBinary, type FlagArgs } from './binary-run.ts'
import type { Host, ToolAnswer, ToolCall } from './host.ts'

/** The tool's arguments, each the `craft audit run` flag of its name: craft-run-flags.mjs's AUDIT_ARGS, listed here so
 * the plugin's tools declare them without loading integrations/shared/. */
export const AUDIT_ARGS = [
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
] as const

export function runAudit(host: Host, args: FlagArgs, call: ToolCall): Promise<ToolAnswer> {
  return runOnBinary(host, 'audit', call, namedFlags('audit', args))
}
