// The light agents' context on OpenCode 2.x: the review-task agent's and the four Rust lens agents' (realm @nick/craft,
// node #714). Three hooks carry these agents' model requests: `context`, the request of a step; `compaction`, the
// request that summarizes the conversation for the agent with the context as the host stored it; and `generate`, a
// request the session is asked outside its steps — the host's cache warming among them, and the session's `generate`
// route. Each sees its request before it goes out; the host keeps what the hook changes in place and drops what it
// returns (2.2.7, realm @nick/craft, node #697). For these agents' requests all three leave the repository's
// instructions and every tool but four out of what the provider gets, closing what an agent's file cannot: a permission
// denies a call, not the offer, and its "*_*" reaches no name without an underscore, craft's own tools among them (node
// #694). Every other agent's request passes as it came.
//   • `system`: the part that carries the instructions keeps the host's own sections only, the date and the
//     environment (node #695). It is read by the list of sections beside its text when the list accounts for the text
//     exactly, else by the text's end — its last environment block must end the text, a trailing newline allowed.
//     A part that names sections and cannot be cut is removed, not sent with the rules; a part naming nothing is
//     left alone.
//   • `messages`: a rule file the host loads on the way (a user message beginning `Instructions from: `) and the
//     notices of the `system` role that are only text are dropped; a system message that is not only text, and a
//     compaction summary, stay — what the summarizer quoted, it quoted.
//   • `tools`: a record is left the four the agent reads a repository with; a list is not read as one.
// The memory recall's agent is lightened the same way, its `tools` left what its file opens — the names that read, a
// memory store's search, look, list, get, read and recall tools among them (realm @nick/craft, node #923).
// A request the hook cannot read costs the host nothing: its shape is left as it came, and a throw is caught and
// said once per reason, never to the request (node #697). What this is worth is measured by the REALITY.md row's run
// on each 2.x bump (node #699).
import { SESSION_TITLES } from './child-run.ts'
import { hasConsumerAgentFile, RUST_LENSES } from './lens-permissions.ts'
import type { V2Context, V2ContextHookInput, V2Registration } from './opencode-v2.js'
import { LOADED_RULES, isList, isRecord, oncePerReason, reasonOf, shippedBody, shippedTools } from './light-agent-shared.ts'
import { RECALL_AGENT, TASK_AGENT } from './review-children.ts'
import { applyTurnBudget } from './turn-budget.ts'
import { wildcard } from './wildcard.ts'

/** A section of the instructions part as 2.2.7 names it under `metadata.experimental.instructions` (node #698). */
type Section = { key: string; text: string }

/** What became of one system part: cut to the host's own sections, removed, or left as it came. */
type Verdict = 'kept' | 'removed' | 'untouched'

/** The sections of the instructions part that are the host's own: the date and the environment (node #695). */
const OWN_SECTIONS = new Set(['core/date', 'core/environment'])
const ENV_HEAD = 'Here is some useful information about the environment you are running in:'
/** The environment block ends the part's text, a trailing newline allowed: what follows it is not known to be the host's. */
const ENV_END = /\n<\/env>\n?$/
const DATE_LINE = /^Today's date: \w{3} \w{3} \d{1,2} \d{4}$/
/** What a light agent reads a repository with; a request is left these four whatever the agent's file denies (node #694). */
const TOOLS = new Set(['glob', 'grep', 'read', 'shell'])

/** Package lenses must come from this instance's current editor pass (realm @nick/craft, node #714). */
function eligible(agent: unknown, packageLenses: ReadonlySet<string> | undefined): agent is string {
  if (typeof agent !== 'string') return false
  if (agent === TASK_AGENT || agent === RECALL_AGENT) return true
  return RUST_LENSES.includes(agent) && (packageLenses === undefined || packageLenses.has(agent))
}

/** The first system part on 2.2.7 carries the effective agent prompt. A name alone may be a consumer's override (#714). */
function isLight(agent: unknown, system: unknown, directory: string, packageLenses: ReadonlySet<string> | undefined): boolean {
  if (!eligible(agent, packageLenses) || !isList(system)) return false
  const prompt = system[0]
  if (!isRecord(prompt) || prompt['type'] !== 'text' || typeof prompt['text'] !== 'string') return false
  const body = shippedBody(agent)
  return body !== '' && prompt['text'].trim() === body && !hasConsumerAgentFile(directory, agent)
}

/**
 * The part's list of sections — an empty one counts — when it is a list of `{key, text}` strings, else undefined.
 */
function sectionsOf(part: Record<string, unknown>): Section[] | undefined {
  const meta = part['metadata']
  const exp = isRecord(meta) ? meta['experimental'] : undefined
  const list = isRecord(exp) ? exp['instructions'] : undefined
  if (!isList(list)) return undefined
  const sections: Section[] = []
  for (const entry of list) {
    if (!isRecord(entry) || typeof entry['key'] !== 'string' || typeof entry['text'] !== 'string') return undefined
    sections.push({ key: entry['key'], text: entry['text'] })
  }
  return sections
}

/** Whether the part's text is exactly its sections joined by blank lines, as 2.2.7 writes it (node #698). */
function faithful(list: Section[], text: string): boolean {
  return list.map(section => section.text).join('\n\n') === text
}

/**
 * The host's own tail of an instructions part read by its text: its last environment block, which must end the text,
 * with the date line before it when there is one. Anything after the block makes the tail unreadable: what a newer
 * host adds there is not known to be its own (node #695).
 */
function ownTail(text: string): string | undefined {
  const at = text.lastIndexOf(ENV_HEAD)
  if (at < 0) return undefined
  const block = text.slice(at)
  if (!ENV_END.test(block)) return undefined
  const head = text.slice(0, at).trimEnd()
  const date = head.slice(head.lastIndexOf('\n') + 1)
  return DATE_LINE.test(date) ? `${date}\n\n${block}` : block
}

/** The list beside the text says what the text now holds; it is rewritten for a trusted list only. */
function setOwnList(part: Record<string, unknown>, own: Section[]): void {
  const meta = part['metadata']
  const exp = isRecord(meta) ? meta['experimental'] : undefined
  if (isRecord(exp)) exp['instructions'] = own
}

/** A trusted list: the text becomes its own sections, or the part goes when it names none. */
function byList(part: Record<string, unknown>, list: Section[]): Verdict {
  const own = list.filter(section => OWN_SECTIONS.has(section.key))
  if (own.length === 0) return 'removed'
  part['text'] = own.map(section => section.text).join('\n\n')
  setOwnList(part, own)
  return 'kept'
}

/**
 * No list to trust: the text's own tail is kept, the list left alone. With no tail, a part that names sections goes
 * and one naming nothing stays.
 */
function byTail(part: Record<string, unknown>, text: string, list: Section[] | undefined): Verdict {
  const tail = ownTail(text)
  if (tail === undefined) return list === undefined ? 'untouched' : 'removed'
  part['text'] = tail
  return 'kept'
}

function trimPart(part: unknown): Verdict {
  if (!isRecord(part)) return 'untouched'
  const text = part['text']
  if (typeof text !== 'string') return 'untouched'
  const list = sectionsOf(part)
  return list !== undefined && faithful(list, text) ? byList(part, list) : byTail(part, text, list)
}

/** The one text of a message that is only text — a string, or text parts joined by newlines — else undefined. */
function textOf(message: Record<string, unknown>): string | undefined {
  const content = message['content']
  if (typeof content === 'string') return content
  if (!isList(content)) return undefined
  const texts: string[] = []
  for (const part of content) {
    if (!isRecord(part) || part['type'] !== 'text' || typeof part['text'] !== 'string') return undefined
    texts.push(part['text'])
  }
  return texts.join('\n')
}

/**
 * A message that carries the repository's instructions: a rule file the host loaded on the way, or a text-only
 * notice of the `system` role (node #695).
 */
function isNotice(message: unknown): boolean {
  if (!isRecord(message)) return false
  const text = textOf(message)
  if (text === undefined) return false
  const role = message['role']
  return role === 'system' || (role === 'user' && text.startsWith(LOADED_RULES))
}

/** Removes from a list, in place and from its end, the items `drop` says removed. */
function cutList(list: unknown, drop: (item: unknown) => boolean): void {
  if (!isList(list)) return
  for (let i = list.length - 1; i >= 0; i--) if (drop(list[i])) list.splice(i, 1)
}

/**
 * Whether a light agent is offered the tool `name`: the four for review-task and the lenses; for the memory recall,
 * what its file's `tools` says, the last pattern matching the name deciding, as 2.x decides (observed on 2.4.3) — a
 * name no pattern matches is not offered (realm @nick/craft, node #923).
 */
export function offers(agent: string, name: string): boolean {
  if (agent !== RECALL_AGENT) return TOOLS.has(name)
  let on = false
  for (const [pattern, opens] of shippedTools(agent)) if (wildcard(pattern, name)) on = opens
  return on
}

/** Leaves a record of tools what the light agent is offered; anything else is not read as one. */
function cutTools(tools: unknown, agent: string): void {
  if (!isRecord(tools)) return
  for (const name of Object.keys(tools)) if (!offers(agent, name)) Reflect.deleteProperty(tools, name)
}

type RequestHook = 'context' | 'compaction' | 'generate'

/**
 * Lighten one model request in place, when it is the review-task agent's or a Rust lens agent's: the instructions part
 * of `system` cut to the host's own sections or removed, the rule files and notices dropped from `messages`, `tools`
 * left the four. On `context` requests for `review-task`, enforces soft/hard turn budgets (turn-budget.ts). Every other
 * agent's request — a name that only begins or ends like a light agent's among them — and anything not shaped as
 * recorded is left as it came (nodes #694, #695, #697, #714).
 */
export function lighten(input: V2ContextHookInput, directory: string, packageLenses?: ReadonlySet<string>, hook: RequestHook = 'context'): void {
  const request: unknown = input
  if (!isRecord(request) || !isLight(request['agent'], request['system'], directory, packageLenses)) return
  cutList(request['system'], part => trimPart(part) === 'removed')
  cutList(request['messages'], isNotice)
  cutTools(request['tools'], String(request['agent']))
  if (hook === 'context' && request['agent'] === TASK_AGENT) {
    const id = typeof request['sessionID'] === 'string' ? request['sessionID'] : undefined
    applyTurnBudget(request, id ? SESSION_TITLES.get(id) : undefined)
  }
}

/**
 * The 2.x hooks that carry a light agent's model requests — `review-task`'s, and the four Rust lens agents': a
 * step's own, the compaction's and a `generate` request's (node #697).
 */
const REQUEST_HOOKS: readonly RequestHook[] = ['context', 'compaction', 'generate']

/**
 * The 2.x plugin's hooks for the light agents: the same lightening on `context`, `compaction` and `generate`, disposed
 * with the plugin. It never costs the host a request: a throw inside a hook is caught and said once per reason on
 * `log`; a 2.x that refuses one registration is said the same way, naming the hook, and the others stand (node #697).
 */
export async function hookLightAgent(
  ctx: V2Context,
  log: (line: string) => void = console.error,
  packageLenses?: ReadonlySet<string>,
): Promise<() => Promise<void>> {
  const say = oncePerReason(log, `review-task, memory-recall and Rust lens agents'`)
  const registrations: V2Registration[] = []
  for (const name of REQUEST_HOOKS) {
    try {
      registrations.push(
        await ctx.session.hook(name, input => {
          try {
            lighten(input, ctx.location.directory, packageLenses, name)
          } catch (e) {
            say(reasonOf(e))
          }
        }),
      )
    } catch (e) {
      say(`${name} hook: ${reasonOf(e)}`)
    }
  }
  return async () => {
    for (const registration of registrations) await registration.dispose()
  }
}
