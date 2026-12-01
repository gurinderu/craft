// craft's check before a reply to a pull request, the OpenCode 2.x side (realm @nick/craft, nodes #838, #840): the
// plugin's `ctx.tool.hook('execute.before')`, where a thrown Error refuses the tool call before it runs and its message
// reaches the model (observed on 2.2.7). For a shell call whose command may publish to a pull request, it runs the
// cached binary's `craft hook pr-reply --opencode` with the input Claude Code's PreToolUse hook gives (`tool_name`,
// `tool_input.command`, `cwd`, `session_id`) and throws the refusal's reason. The decision and the hook log are the
// binary's. It never downloads the binary (the work hook starts that, work-hook.ts) and fails open: an absent or
// failing binary, a check that could not be made, or a 2.x without the hook lets the command run. What stopped the
// check is said to the human as Claude Code's systemMessage is: logged (OpenCode's log takes stderr) and shown as a
// toast through the review footer's channel (progress-rpc.ts, review-footer.mjs) where 2.x has one; an absent or failing
// binary once per session, and only where the hooks speak (integrations/shared/craft-hook-repo.sh). 1.x is not
// covered: its `tool.execute.before` is unobserved (#840).
import { homedir } from 'node:os'
import path from 'node:path'
import type { V2Context, V2ToolExecuteEvent } from './opencode-v2.js'
import type { Say } from './progress-rpc.ts'
import { outcome, speaks } from './work-hook.ts'

type Env = Record<string, string | undefined>

// The shell tool's names: 2.2.7's model calls `shell` (observed, #840); `bash` is 1.x's name for the same tool.
const SHELL = new Set(['shell', 'bash'])
// Within the binary's own deadline for the whole check, 25 s (cli/bin/craft/src/hook/role/reply/deadline.rs).
const LIMIT_MS = 30_000
const LINE = 'craft: could not check this PR reply for a re-review of its fix commits'

// `gh` followed, past blanks and line continuations, by `pr` or `api`.
const GH = /gh(?:[ \t]|\\\n)*(?:pr|api)/

/** The cheap text test of the command before the binary, as integrations/shared/pr-reply-hook.sh makes it. */
function mayPublish(command: string): boolean {
  return GH.test(command) && ['comment', 'review'].some(s => command.includes(s))
}

type Said = { hookSpecificOutput?: { permissionDecision?: string; permissionDecisionReason?: string }; systemMessage?: unknown }

/** The binary's output read: the refusal's reason, or the line for the human; neither when it lets the command run. */
function readOut(stdout: string): { refusal?: string; line?: string } {
  try {
    const out = JSON.parse(stdout) as Said
    const specific = out.hookSpecificOutput
    if (specific?.permissionDecision === 'deny') return { refusal: specific.permissionDecisionReason ?? 'craft: refused' }
    return typeof out.systemMessage === 'string' ? { line: out.systemMessage } : {}
  } catch {
    return {}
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

/** The shell call's command and directory, or null for any other call: another tool's input is never read. */
function shellCall(event: V2ToolExecuteEvent, directory: string): { command: string; cwd: string } | null {
  if (!SHELL.has(event.tool)) return null
  const input: unknown = event.input
  const fields = typeof input === 'object' && input !== null ? (input as Record<string, unknown>) : {}
  const command = typeof fields['command'] === 'string' ? fields['command'] : ''
  const workdir = fields['workdir']
  return { command, cwd: typeof workdir === 'string' && workdir ? path.resolve(directory, workdir) : directory }
}

/** The `execute.before` callback for the workspace `directory`: throws the binary's refusal of a shell call. */
function prReplyCheck(directory: string, home: string, env: Env, say: Say) {
  const told = new Set<string>()
  const tell = (sessionID: string, line: string) => {
    console.error(line)
    say({ sessionID, line, done: true })
  }
  // An absent or failing binary: once per session, where the hooks speak.
  const missing = async (sessionID: string, cwd: string, why: string) => {
    if (told.has(sessionID) || !(await speaks({ directory: cwd, home, env }))) return
    told.add(sessionID)
    tell(sessionID, `${LINE}: ${why}.`)
  }
  return async (event: V2ToolExecuteEvent): Promise<void> => {
    const call = shellCall(event, directory)
    if (!call || !mayPublish(call.command)) return
    const bin = await cached(env, home)
    if (!bin) return missing(event.sessionID, call.cwd, 'the craft binary is not on this machine yet; a craft review fetches it')
    const input = { session_id: event.sessionID, cwd: call.cwd, hook_event_name: 'PreToolUse', tool_name: 'Bash', tool_input: { command: call.command } }
    const out = await outcome(bin, ['hook', 'pr-reply', '--opencode'], input, { ...env, HOME: home }, LIMIT_MS)
    if (out === null) return missing(event.sessionID, call.cwd, 'the craft binary failed')
    const { refusal, line } = readOut(out)
    if (refusal) throw new Error(refusal)
    if (line) tell(event.sessionID, line)
  }
}

/** Registers the check on a 2.x that has the hook, its lines for the human said on `say`; resolves to its disposer. */
export async function hookPrReply(ctx: V2Context, home: string = homedir(), env: Env = process.env, say: Say = () => undefined): Promise<() => Promise<void>> {
  if (typeof ctx.tool.hook !== 'function') return async () => {}
  const reg = await ctx.tool.hook('execute.before', prReplyCheck(ctx.location.directory, home, env, say))
  return () => reg.dispose()
}
