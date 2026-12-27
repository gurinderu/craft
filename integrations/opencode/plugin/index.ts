// craft-rust opencode plugin — one module for both OpenCode runtimes. Its default export carries both entries:
//   • `server(input)` — 1.x reads `{id, server}` (observed on opencode 1.19.5) and gets the 1.x hooks (host-v1.ts)
//   • `setup(ctx)`    — 2.x reads `{id, setup}` (observed on opencode 2.2.7, which ignores `server`) and gets the
//                       same tools and hook through ctx.tool /
//                       ctx.session / ctx.event (host-v2.ts)
// CONTAINED:
//   • registers craft's workflow tools (tools.ts); on 2.x their runs go on in the background (background.ts), one record
//     each in the plugin storage until the answer is delivered, and `craft-run` tells their state and stops them
//   • and craft's hook at the moment of work (work-hook.ts): it only remembers subagent sessions, logs
//     compactions, and adds lines to a review request in a repo that declares its roles or work rules — on 1.x a
//     synthetic part of the message, on 2.x the system text of the session's model requests, never its message —
//     silent elsewhere, off with CRAFT_ROLE_HOOK=0 (realm @nick/craft, nodes #288, #290)
//   • on 2.x, refuses a shell call that publishes to a pull request while its head carries fix commits no craft review
//     has read (pr-reply-hook.ts, the binary's `craft hook pr-reply`; realm @nick/craft, node #838), saying a check it
//     could not make as a toast on the review footer's channel — the one tool call it intercepts; it intercepts no permission; it edits the light agents' model requests in place, leaving the
//     repository's instructions out of them — the review-task agent's and the four Rust lens agents' on 2.x, which
//     lightens the system parts, messages and tools of a step's, a compaction's and a `generate` request
//     (light-agent.ts), and the review-task agent's alone on 1.x, the system text alone, which is all its hook sees
//     (light-agent-v1.ts)
//   • talks only to the local opencode server; opens no ports, no outbound network of its own, no telemetry (the
//     pr-reply check's binary asks GitHub through the user's `gh`); the hooks write one line per firing to
//     ~/.craft/hooks.jsonl, and on 2.x the work hook keeps what each session was told in one small file per session
//     under ~/.craft/said/ (private to the user, removed when the session is deleted, pruned once the hook log no
//     longer holds the session's line: work-said-disk.ts, work-said-prune.ts)
//   • the 5 review subagents stay hidden (their own frontmatter: hidden: true)
//   • on 2.x, installed as the package (`opencode plugin add`), also registers craft's agents, commands and skills,
//     which 2.x reads from no folder inside a package (plugin-content.ts)
import type { PluginInput, PluginModule } from '@opencode-ai/plugin'
import { v2Setup } from './host-v2.ts'
import { registerOrSay } from './plugin-content.ts'
import { hookLightAgent } from './light-agent.ts'
import { hookPrReply } from './pr-reply-hook.ts'
import { progressChannel } from './progress-rpc.ts'
import type { V2Context } from './opencode-v2.js'
import { ENGINE_SESSIONS } from './child-run.ts'
import { TOOLS, withoutContent } from './tools.ts'
import { workHook } from './work-hook.ts'

const craft: PluginModule & { id: string; setup(ctx: V2Context): Promise<() => Promise<void>> } = {
  id: 'craft-rust',
  server: async (input: PluginInput) => {
    // Loaded here only: host-v1.ts imports @opencode-ai/plugin at run time, and the 2.x package installs no
    // dependencies (realm @nick/craft, node #515), so 2.x, which never calls `server`, never reaches it.
    const { v1Hooks } = await import('./host-v1.ts')
    return v1Hooks(input, TOOLS, workHook(input.directory, ENGINE_SESSIONS))
  },
  setup: async ctx => {
    // A 2.x whose editors refuse keeps the tools; the failure is logged and the review answers with it.
    const content = await registerOrSay(ctx)
    const tools = content.failed === undefined ? TOOLS : withoutContent(TOOLS, content.failed)
    // One footer channel: the review's progress and the pr-reply check's lines for the human.
    const channel = await progressChannel(ctx)
    const rest = await v2Setup(ctx, tools, workHook(ctx.location.directory, ENGINE_SESSIONS), channel)
    const lighten = await hookLightAgent(ctx, undefined, content.packageLenses)
    // A host that refuses the hook keeps the tools: the check fails open (realm @nick/craft, node #838).
    const reply = await hookPrReply(ctx, undefined, undefined, channel.say).catch(() => async () => {})
    return () => disposeAll([reply, lighten, rest, () => content.dispose(), () => channel.dispose()])
  },
}

/** Runs every disposer in order, a failed one skipping none of the rest; rejects with the first failure. */
async function disposeAll(disposers: (() => Promise<void>)[]): Promise<void> {
  let failed: { error: unknown } | undefined
  for (const dispose of disposers) {
    try {
      await dispose()
    } catch (error) {
      failed ??= { error }
    }
  }
  if (failed) throw failed.error
}

export default craft
