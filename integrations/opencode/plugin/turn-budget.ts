// Per-task turn soft/hard budget for `review-task` sessions on OpenCode 2.x (light-agent.ts): prevents runaway
// exploration loops by warning the model as it approaches its turn cap and stripping all tool definitions once the
// hard cap is reached so it must emit its final ```craft-answer JSON immediately from what it already read.
import { isList, isRecord } from './light-agent-shared.ts'

const DEFAULT_CAP = 16
const TIGHT_CAP = 8
const DEEP_CAP = 20
const MAX_ENV_CAP = 200
const SOFT_MARGIN = 2

const TIGHT_TASK = /^(?:craft\s+\w+:\s*)?(?:verify(?:-batch)?|scout|dedup)(?:$|[\s:])/i
const DEEP_TASK = /^(?:craft\s+\w+:\s*)?lens:(?:[^:\s]+:)?(?:reconciler|negative-space)(?:$|[\s:])/i

/** Parse `CRAFT_OPENCODE_MAX_TURNS` when set to a positive integer within bounds, else undefined. */
function envCap(env: NodeJS.ProcessEnv): number | undefined {
  const raw = env['CRAFT_OPENCODE_MAX_TURNS']?.trim()
  if (!raw || !/^\d+$/.test(raw)) return undefined
  const n = Number(raw)
  return Number.isInteger(n) && n >= 1 && n <= MAX_ENV_CAP ? n : undefined
}

/** Turn cap for a `review-task` session: `CRAFT_OPENCODE_MAX_TURNS`, else task-kind cap from its title, else 16. */
function turnCap(title: string | undefined, env: NodeJS.ProcessEnv): number {
  const override = envCap(env)
  if (override !== undefined) return override
  if (title && TIGHT_TASK.test(title)) return TIGHT_CAP
  if (title && DEEP_TASK.test(title)) return DEEP_CAP
  return DEFAULT_CAP
}

/** Count completed assistant turns in the outgoing model request's `messages`. */
function assistantTurns(messages: unknown): number {
  if (!isList(messages)) return 0
  let count = 0
  for (const message of messages) {
    if (isRecord(message) && message['role'] === 'assistant') count++
  }
  return count
}

/** Remove every tool from a request's mutable `tools` record so the model cannot call tools on its final turn. */
function stripAllTools(tools: unknown): void {
  if (!isRecord(tools)) return
  for (const name of Object.keys(tools)) Reflect.deleteProperty(tools, name)
}

/** Append one plain text system part to a request's mutable `system` list. */
function appendSystem(system: unknown, text: string): void {
  if (isList(system)) system.push({ type: 'text', text })
}

/**
 * Enforce soft and hard turn budgets on an outgoing `review-task` `context` request in place:
 * - below `max(1, cap - 2)` assistant turns: untouched
 * - at `[soft, cap)`: appends a wrap-up system notice naming remaining turns
 * - at `>= cap`: strips all `tools` and appends a final-answer system instruction
 */
export function applyTurnBudget(request: Record<string, unknown>, title?: string, env: NodeJS.ProcessEnv = process.env): void {
  const cap = turnCap(title, env)
  const turns = assistantTurns(request['messages'])
  const soft = Math.max(1, cap - SOFT_MARGIN)
  if (turns < soft) return
  if (turns >= cap) {
    stripAllTools(request['tools'])
    appendSystem(
      request['system'],
      `Turn budget reached (${turns}/${cap} turns). Tools are disabled for this final turn. Emit your final \`\`\`craft-answer JSON immediately from what you have already read; do not attempt further exploration or tool calls.`,
    )
    return
  }
  const remaining = cap - turns
  const noun = remaining === 1 ? 'turn remains' : 'turns remain'
  appendSystem(
    request['system'],
    `Turn budget notice: ${remaining} ${noun} (${turns}/${cap} used). Stop exploring and emit your final \`\`\`craft-answer JSON now.`,
  )
}
