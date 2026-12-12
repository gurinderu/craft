// What the light agents' lightenings share: 2.x's (light-agent.ts), the review-task agent's and the four Rust lens
// agents' and the memory recall's alike (realm @nick/craft, nodes #714, #923), and 1.x's (light-agent-v1.ts), the
// review-task agent's and the memory recall's.
import { readFileSync } from 'node:fs'
import { parseMarkdown, type Markdown } from './frontmatter.ts'

/** How a rule file the host loaded on the way begins (realm @nick/craft, nodes #695, #698). */
export const LOADED_RULES = 'Instructions from: '

export function isRecord(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null && !Array.isArray(v)
}

export function isList(v: unknown): v is unknown[] {
  return Array.isArray(v)
}

/** The reason of whatever was thrown, as one line can say it. */
export function reasonOf(e: unknown): string {
  return e instanceof Error ? e.message : String(e)
}

/**
 * One line per distinct reason: a defect met on every request is not said on every request. `whose` names, in each
 * reach's own words, the agents whose context the reach lightens.
 */
export function oncePerReason(log: (line: string) => void, whose: string): (reason: string) => void {
  const said = new Set<string>()
  return reason => {
    if (said.has(reason)) return
    said.add(reason)
    log(`craft: could not lighten the ${whose} context on this OpenCode: ${reason}`)
  }
}

const files = new Map<string, Markdown>()

/** The plugin's own agent file, read once per id — never the consumer's config file. */
function shipped(id: string): Markdown {
  const cached = files.get(id)
  if (cached !== undefined) return cached
  const file = parseMarkdown(readFileSync(new URL(`../agents/${id}.md`, import.meta.url), 'utf8'))
  files.set(id, file)
  return file
}

/** The prompt of the plugin's own agent file. */
export function shippedBody(id: string): string {
  return shipped(id).body
}

/** The `tools` of the plugin's own agent file, each pattern with whether it opens or closes, in the file's order. */
export function shippedTools(id: string): [string, boolean][] {
  const tools = shipped(id).data['tools']
  return typeof tools === 'object' ? Object.entries(tools).map(([pattern, on]) => [pattern, on === true]) : []
}
