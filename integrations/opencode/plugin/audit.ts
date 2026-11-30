// The audit of a whole project on OpenCode: `craft audit run --backend opencode --delegate` (realm @nick/craft, nodes
// #562 B9, #588, #592), its tasks child sessions of the calling session as the review's are (binary-run.ts). The binary
// scouts, batches, judges, verifies, writes the report and files the run's record; the tool's arguments are its flags,
// mirrored by name, `path` repeatable.
import { flagsOf, runOnBinary, type FlagArgs } from './binary-run.ts'
import type { Host, ToolAnswer, ToolCall } from './host.ts'

/** The tool's arguments, each the `craft audit run` flag of its name. */
export const AUDIT_ARGS = ['path', 'batch-bytes', 'lens-agents', 'cwd', 'run', 'models', 'concurrency'] as const

export function runAudit(host: Host, args: FlagArgs, call: ToolCall): Promise<ToolAnswer> {
  return runOnBinary(host, 'audit', call, ({ flagWords }) => Promise.resolve({ flags: flagsOf(AUDIT_ARGS, args, flagWords, ['path']) }))
}
