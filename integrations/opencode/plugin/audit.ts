// The audit of a whole project on OpenCode: `craft audit run --backend opencode --delegate` (realm @nick/craft, nodes
// #562 B9, #588, #592), its tasks child sessions of the calling session as the review's are (binary-run.ts). The binary
// scouts, batches, judges, verifies, writes the report and files the run's record; the tool's arguments are its flags,
// mirrored by name, `path` repeatable, and `dimensions` "false" its `--no-dimensions` (realm @nick/craft, node #774).
import { flagsOf, runOnBinary, type FlagArgs } from './binary-run.ts'
import type { Host, ToolAnswer, ToolCall } from './host.ts'

/** The tool's arguments, each the `craft audit run` flag of its name. */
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

/** The arguments that are a flag with a value. */
const VALUED = AUDIT_ARGS.filter(a => !['dimensions', 'recall', 'recall-degraded'].includes(a))

/** A named boolean switch: "false" emits its --no-* flag; absent or "true" emits none. */
function switchFlag(name: string, given: string | undefined): string[] | { refused: string } {
  const v = given?.trim() ?? ''
  if (v === '' || v === 'true') return []
  if (v === 'false') return [`--no-${name}`]
  return { refused: `${name}=${JSON.stringify(given)} refused: not "true" or "false". Nothing ran.` }
}

export function runAudit(host: Host, args: FlagArgs, call: ToolCall): Promise<ToolAnswer> {
  return runOnBinary(host, 'audit', call, ({ flagWords }) => {
    const dimensions = switchFlag('dimensions', args['dimensions'])
    if (!Array.isArray(dimensions)) return Promise.resolve({ answer: { title: 'craft audit: INCOMPLETE', output: dimensions.refused } })
    const recall = switchFlag('recall', args['recall'])
    if (!Array.isArray(recall)) return Promise.resolve({ answer: { title: 'craft audit: INCOMPLETE', output: recall.refused } })
    const degraded = args['recall-degraded']
    return Promise.resolve({
      flags: [...flagsOf(VALUED, args, flagWords, ['path']), ...dimensions, ...recall, ...(degraded === undefined ? [] : [`--recall-degraded=${degraded}`])],
    })
  })
}
