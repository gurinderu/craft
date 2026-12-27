// The tasks a craft binary's run hands back with `--delegate` (realm @nick/craft, nodes #496, #626, #627): each `task`
// event run by the host's tool and its reply written to the binary's stdin under the event's key, a `task_cancelled`
// event aborting that task (craft-run.mjs runs the binary). The OpenCode plugin's reply lines are held, for it and the
// binary alike, by integrations/opencode/plugin/reply-line-cases.json.

/** @typedef {import('./craft-run-events.mjs').Kind} Kind */
/** @typedef {import('./craft-run-events.mjs').ReviewEvent} ReviewEvent */
/** @typedef {{ key: number, id: string, label: string, agent: string | null, model: string | null, cwd: string, prompt: string }} DelegatedTask  a `task` event of `--delegate`: cwd the repository the task reviews */
/** @typedef {{actual_agent?: string, actual_models?: string[], identity_source?: string}} Identity  host evidence, never the requested configuration */
/** @typedef {{input: number, output: number, cache_read: number, cache_write: number}} Tokens  reasoning counted as output */
/** @typedef {{tokens?: Tokens, cost_usd?: number}} Spend  what the host said the task spent, each part only when it said it (realm @nick/craft, node #904) */
/** @typedef {Identity & Spend & {text: string}} TaskReply */
/** @typedef {(task: DelegatedTask, signal: AbortSignal) => Promise<string | TaskReply>} RunTask  legacy text or text with host identity and spend; a rejection is its failure */

/** @param {unknown} e @returns {string} */
const messageOf = e => (e instanceof Error ? e.message : String(e))

/** @param {unknown} v @returns {v is string | null} */
const textOrNull = v => v === null || typeof v === 'string'

/**
 * A `task` event as the task it hands out, or null when one of its fields is not as `--delegate` writes it.
 * @param {ReviewEvent} e @returns {DelegatedTask | null}
 */
export function taskOf(e) {
  const { key, id, label, agent, model, cwd, prompt } = e
  const texts = [id, label, cwd, prompt].every(v => typeof v === 'string')
  if (typeof key !== 'number' || !texts || !textOrNull(agent) || !textOrNull(model)) return null
  return /** @type {DelegatedTask} */ ({ key, id, label, agent, model, cwd, prompt })
}

/**
 * The delegated tasks of one run: `heard` takes a `task` or `task_cancelled` event, `reply` writes a reply line to the
 * binary, `warn` hears an event it passes over, and `stop` aborts every task still running: once the binary is gone, or as it is
 * asked to stop, when it may still read their replies.
 * @param {RunTask} onTask @param {(line: string) => void} reply @param {(line: string) => void} [warn] @param {Kind} [kind]
 */
export function delegation(onTask, reply, warn = () => {}, kind = 'review') {
  /** @type {Map<number, AbortController>} */
  const running = new Map()
  /** @param {ReviewEvent} event */
  const heard = event => {
    const key = event['key']
    if (typeof key !== 'number') {
      if (event.type === 'task' || event.type === 'task_cancelled') warn(`craft ${kind}: a ${event.type} event with no number key was passed over`)
      return
    }
    if (event.type === 'task_cancelled') running.get(key)?.abort()
    if (event.type !== 'task') return
    const task = taskOf(event)
    if (!task) {
      reply(JSON.stringify({ key, error: 'the task event was not well-formed' }))
      return
    }
    const stop = new AbortController()
    running.set(key, stop)
    // A throw before onTask returns its promise is its failure too, never one of the stream's reader.
    Promise.resolve()
      .then(() => onTask(task, stop.signal))
      .then(
        result => {
          // The key first, where the binary finds it in a line it cannot read whole (delegate_read.rs).
          reply(JSON.stringify(typeof result === 'string' ? { key, text: result } : { key, ...result }))
        },
        (/** @type {unknown} */ e) => {
          reply(JSON.stringify({ key, error: messageOf(e) }))
        },
      )
      .finally(() => running.delete(key))
      // A reply that cannot be written is lost with the binary (its stdin's error is handled there): said, never an
      // unhandled rejection in the host.
      .catch((/** @type {unknown} */ e) => {
        warn(`craft ${kind}: the reply to task ${String(key)} could not be written: ${messageOf(e)}`)
      })
  }
  const stop = () => {
    for (const s of running.values()) s.abort()
  }
  return { heard, stop }
}
