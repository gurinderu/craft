// craft's check before a reply to a pull request, the OpenCode 2.x side (realm @nick/craft, nodes #838, #840): the
// plugin's `ctx.tool.hook('execute.before')`, where a thrown Error refuses the tool call before it runs and its message
// reaches the model (observed on 2.2.7). For a shell call whose command may publish to a pull request, it runs the
// cached binary's `craft hook pr-reply --opencode` with the input Claude Code's PreToolUse hook gives (`tool_name`,
// `tool_input.command`, `cwd`, `session_id`) and throws the refusal's reason. The decision and the hook log are the
// binary's. It never downloads the binary (the work hook starts that, work-hook.ts) and fails open: an absent or
// failing binary, a check that could not be made, or a 2.x without the hook lets the command run. 1.x is not covered:
// its `tool.execute.before` is unobserved (#840).
import { homedir } from 'node:os'
import path from 'node:path'
import type { V2Context, V2ToolExecuteEvent } from './opencode-v2.js'
import { output } from './work-hook.ts'

type Env = Record<string, string | undefined>

// The shell tool's names: 2.2.7's model calls `shell` (observed, #840); `bash` is 1.x's name for the same tool.
const SHELL = new Set(['shell', 'bash'])
// Within the binary's own bounds: two GitHub calls of 10 s each and git.
const LIMIT_MS = 30_000

/** The cheap text test before the binary, as integrations/shared/pr-reply-hook.sh makes it. */
function mayPublish(command: string): boolean {
  return command.includes('gh') && ['pr comment', 'pr review', '/comments', '/reviews'].some(s => command.includes(s))
}

/** The refusal's reason in the binary's output; null when it lets the command run. */
function refusalIn(stdout: string): string | null {
  try {
    const out = JSON.parse(stdout) as { hookSpecificOutput?: { permissionDecision?: string; permissionDecisionReason?: string } }
    const specific = out.hookSpecificOutput
    return specific?.permissionDecision === 'deny' ? (specific.permissionDecisionReason ?? 'craft: refused') : null
  } catch {
    return null
  }
}

async function cached(env: Env, home: string): Promise<string | null> {
  try {
    const { cachedBinary } = await import('../../shared/craft-bin.mjs')
    return cachedBinary(env, home)
  } catch {
    return null
  }
}

/** The `execute.before` callback for the workspace `directory`: throws the binary's refusal of a shell call. */
function prReplyCheck(directory: string, home: string, env: Env) {
  return async (event: V2ToolExecuteEvent): Promise<void> => {
    const command = typeof event.input['command'] === 'string' ? event.input['command'] : ''
    if (!SHELL.has(event.tool) || !mayPublish(command)) return
    const bin = await cached(env, home)
    if (!bin) return
    const workdir = event.input['workdir']
    const cwd = typeof workdir === 'string' && workdir ? path.resolve(directory, workdir) : directory
    const input = { session_id: event.sessionID, cwd, hook_event_name: 'PreToolUse', tool_name: 'Bash', tool_input: { command } }
    const reason = refusalIn(await output(bin, ['hook', 'pr-reply', '--opencode'], input, { ...env, HOME: home }, LIMIT_MS))
    if (reason) throw new Error(reason)
  }
}

/** Registers the check on a 2.x that has the hook; resolves to its disposer. */
export async function hookPrReply(ctx: V2Context, home: string = homedir(), env: Env = process.env): Promise<() => Promise<void>> {
  if (typeof ctx.tool.hook !== 'function') return async () => {}
  const reg = await ctx.tool.hook('execute.before', prReplyCheck(ctx.location.directory, home, env))
  return () => reg.dispose()
}
