// The audit of a whole project on OpenCode: `craft audit run --backend opencode --delegate` (realm @nick/craft, nodes
// #562 B9, #588, #592), its tasks child sessions of the calling session as the review's are (binary-run.ts). The binary
// scouts, batches, judges, verifies, writes the report and files the run's record; the tool's arguments are its flags,
// mirrored by name, `path` repeatable, and `dimensions` "false" its `--no-dimensions` (realm @nick/craft, node #774).
import { flagsOf, runOnBinary, type FlagArgs } from './binary-run.ts'
import type { Host, ToolAnswer, ToolCall } from './host.ts'

/** The tool's arguments, each the `craft audit run` flag of its name. */
export const AUDIT_ARGS = ['path', 'batch-bytes', 'lens-agents', 'cwd', 'run', 'models', 'concurrency', 'dimensions'] as const

/** The arguments that are a flag with a value. */
const VALUED = AUDIT_ARGS.filter(a => a !== 'dimensions')

/** The `--no-dimensions` the `dimensions` argument asks for, or why it is refused: only "true" or "false". */
function dimensionsFlag(given: string | undefined): string[] | { refused: string } {
  const v = given?.trim() ?? ''
  if (v === '' || v === 'true') return []
  if (v === 'false') return ['--no-dimensions']
  return { refused: `dimensions=${JSON.stringify(given)} refused: not "true" or "false". Nothing ran.` }
}

export function runAudit(host: Host, args: FlagArgs, call: ToolCall): Promise<ToolAnswer> {
  return runOnBinary(host, 'audit', call, ({ flagWords }) => {
    const dimensions = dimensionsFlag(args['dimensions'])
    if (!Array.isArray(dimensions)) return Promise.resolve({ answer: { title: 'craft audit: INCOMPLETE', output: dimensions.refused } })
    return Promise.resolve({ flags: [...flagsOf(VALUED, args, flagWords, ['path']), ...dimensions] })
  })
}
