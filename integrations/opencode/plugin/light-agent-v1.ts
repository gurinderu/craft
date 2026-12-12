// The light review-task agent's system text on OpenCode 1.x (realm @nick/craft, node #707), and the memory recall's
// agent's the same way (#923). The 1.x host calls one
// hook, `experimental.chat.system.transform` (node #294), on every request of a session — the session title's among
// them — and names no agent in its input; a request is the agent's when its system text opens with the whole prompt of
// the agent's file (opencode 1.19.5), ending there or at a line break — its first sentence alone is a consumer's
// override as much as ours (node #781). An override that keeps the whole prompt and only adds lines after it reads as
// ours: by the text it is the host's own lines that follow. In such a request every rule file the host loaded is cut
// from every string of `system`, from the first line that begins as one to that string's end, and a string left empty
// leaves the array. Every other request passes as it came. The request's tools are not this hook's to change: what the
// agent is offered is closed by its file (node #691).
import { LOADED_RULES, isList, shippedBody } from './light-agent-shared.ts'
import { RECALL_AGENT, TASK_AGENT } from './review-children.ts'

/** A line that opens as a rule file the host loaded: `LOADED_RULES` has no character a pattern reads. */
const RULE_FILE_LINE = new RegExp(`^${LOADED_RULES}`, 'm')

/** Whether a system text opens with the whole prompt of review-task's or the memory recall's file, as its session's does. */
function isShipped(text: string): boolean {
  return [TASK_AGENT, RECALL_AGENT].some(id => {
    const prompt = shippedBody(id)
    return prompt !== '' && (text === prompt || text.startsWith(`${prompt}\n`))
  })
}

/**
 * Lighten one request's `system` in place when it is the review-task agent's: every rule file the host loaded is cut
 * from each string, a string left empty is removed. Any other session's text passes as it came.
 */
export function lightenSystem(system: unknown): void {
  if (!isList(system) || typeof system[0] !== 'string' || !isShipped(system[0])) return
  for (let i = system.length - 1; i >= 0; i--) {
    const text = system[i]
    if (typeof text !== 'string') continue
    const at = text.search(RULE_FILE_LINE)
    if (at < 0) continue
    if (at === 0) system.splice(i, 1)
    else system[i] = text.slice(0, at)
  }
}
