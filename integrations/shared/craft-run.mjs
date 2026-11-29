// One run of the craft binary for a host whose tool runs it — pi's extension (integrations/pi/pi-extension.mjs) and
// OpenCode's `review`, `triage-findings` and `audit` tools (integrations/opencode/plugin/binary-run.ts):
// `bin/craft <kind> run --backend <host> --events json` as its own process (realm @nick/craft, nodes #499, #500, #616),
// its stderr read as the event stream (#506), its stdout as the answer — the review's `## Verdict` block, the triage's
// plan file, the audit's verdict and report. What it reports for a view: the progress so far as one line, and the
// kind's last event once it ends. With `onTask` the run delegates its tasks (`--delegate`): each `task` event is run by
// the host's tool — OpenCode's child sessions (realm @nick/craft, nodes #496, #626, #627) — and its reply written to
// the binary's stdin under the event's key; a `task_cancelled` event aborts that task.
import { spawn } from 'node:child_process'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { HELD_APART } from './cli-review-findings.mjs'

/** The wrapper beside this plugin's integrations/shared/. */
export const WRAPPER = path.join(path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..'), 'bin', 'craft')

/** @typedef {'review' | 'triage' | 'audit'} Kind  the binary's command whose `run` the host drives */
/** @typedef {{ type: string } & Record<string, unknown>} ReviewEvent */
/** @typedef {{ phase: string, round: number, running: number, done: number, failed: number, line: string }} Progress */
/** @typedef {{ verdict: string, report: string | null, run: string | null, findings: string[] }} Summary */
/** @typedef {{ key: number, id: string, label: string, agent: string | null, model: string | null, cwd: string, prompt: string }} DelegatedTask  a `task` event of `--delegate`: cwd the repository the task reviews */
/** @typedef {(task: DelegatedTask, signal: AbortSignal) => Promise<string>} RunTask  the task's reply text; a rejection is its failure, said to the binary */
/** @typedef {{ code: number, answer: string, result: ReviewEvent | null, said: string[], progress: Progress }} Outcome  said: the stderr lines that were no event (the wrapper's own failure) */

/** The last event of each kind's run (cli/bin/craft/src/run/events.rs). @type {Record<Kind, string>} */
const RESULT = { review: 'result', triage: 'triage_result', audit: 'audit_result' }

export const START = Object.freeze(/** @type {Progress} */ ({ phase: '', round: 0, running: 0, done: 0, failed: 0, line: '' }))

/**
 * The words of `text` as a shell would split them, single and double quotes kept together; no expansion.
 * @param {string} text @returns {string[]}
 */
export function flagWords(text) {
  /** @type {string[]} */
  const words = []
  for (const m of text.matchAll(/(?:[^\s"']+|"[^"]*"|'[^']*')+/g)) words.push(m[0].replace(/"([^"]*)"|'([^']*)'/g, '$1$2'))
  return words
}

/** What each event changes in the progress. @type {Record<string, (p: Progress, e: ReviewEvent) => Progress>} */
const STEPS = {
  phase: (p, e) => ({ ...p, phase: String(e['name']) }),
  round: (p, e) => ({ ...p, phase: String(e['phase']), round: Number(e['round']) }),
  task_started: p => ({ ...p, running: p.running + 1 }),
  task_finished: p => ({ ...p, running: Math.max(0, p.running - 1), done: p.done + 1 }),
  task_failed: p => ({ ...p, running: Math.max(0, p.running - 1), failed: p.failed + 1 }),
  log: (p, e) => ({ ...p, line: String(e['line']) }),
  usage_limit: (p, e) => ({ ...p, line: `usage limit: ${String(e['text'])}` }),
}

/** The progress after `event`. @param {Progress} p @param {ReviewEvent} event @returns {Progress} */
export const advance = (p, event) => STEPS[event.type]?.(p, event) ?? p

/** The progress as one line. @param {Progress} p @param {Kind} [kind] */
export function progressLine(p, kind = 'review') {
  const where = `${p.phase || 'starting'}${p.round ? `, round ${p.round}` : ''}`
  const tasks = `${p.running} running, ${p.done} done${p.failed ? `, ${p.failed} failed` : ''}`
  return `craft ${kind}: ${where} — ${tasks}`
}

/** The event a stderr line is, or null for any other line. @param {string} line @returns {ReviewEvent | null} */
function eventOf(line) {
  if (!line.startsWith('{')) return null
  try {
    /** @type {unknown} */
    const value = JSON.parse(line)
    return value && typeof value === 'object' && 'type' in value && typeof value.type === 'string' ? /** @type {ReviewEvent} */ (value) : null
  } catch {
    return null
  }
}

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
 * binary, `warn` hears an event it passes over, and `stop` aborts every task still running once the binary is gone.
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
        text => {
          reply(JSON.stringify({ key, text }))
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

/**
 * The run of `kind` (the review unless named) to its end. `onProgress` hears each change; an abort of `signal` stops
 * the process and rejects. `onTask`, when given, runs each task the binary delegates.
 * @param {{ kind?: Kind, backend: string, args: string[], cwd: string, env?: NodeJS.ProcessEnv, signal?: AbortSignal, onProgress?: (p: Progress) => void, onTask?: RunTask, wrapper?: string }} o
 * @returns {Promise<Outcome>}
 */
export function runCraft({ kind = 'review', backend, args, cwd, env = process.env, signal, onProgress = () => {}, onTask, wrapper = WRAPPER }) {
  return new Promise((resolve, reject) => {
    const delegated = onTask ? ['--delegate'] : []
    const child = spawn('sh', [wrapper, kind, 'run', '--backend', backend, '--events', 'json', ...delegated, ...args], {
      cwd,
      env,
      stdio: ['pipe', 'pipe', 'pipe'],
      ...(signal ? { signal } : {}),
    })
    // A reply after the binary is gone is lost with it: the write's error is not the run's. A run that delegates
    // nothing reads no input: it gets an empty one.
    child.stdin.on('error', () => undefined)
    if (!onTask) child.stdin.end()
    /** @type {{ answer: string, rest: string, progress: Progress, result: ReviewEvent | null, said: string[] }} */
    const out = { answer: '', rest: '', progress: START, result: null, said: [] }
    const tasks = onTask
      ? delegation(
          onTask,
          line => {
            if (child.stdin.writable) child.stdin.write(`${line}\n`)
          },
          line => out.said.push(line),
          kind,
        )
      : null
    const take = (/** @type {string} */ line) => {
      const event = eventOf(line)
      if (!event) {
        if (line.trim()) out.said.push(line)
        return
      }
      if (event.type === RESULT[kind]) out.result = event
      tasks?.heard(event)
      const next = advance(out.progress, event)
      if (next !== out.progress) onProgress((out.progress = next))
    }
    child.stdout.setEncoding('utf8').on(
      'data',
      /** @param {string} chunk */ chunk => {
        out.answer += chunk
      },
    )
    child.stderr.setEncoding('utf8').on('data', (/** @type {string} */ chunk) => {
      const lines = (out.rest + chunk).split('\n')
      out.rest = lines.pop() ?? ''
      lines.forEach(take)
    })
    child.on('error', e => {
      tasks?.stop()
      reject(e)
    })
    child.on('close', code => {
      take(out.rest)
      tasks?.stop()
      resolve({ code: code ?? 1, answer: out.answer, result: out.result, said: out.said, progress: out.progress })
    })
  })
}

/** The `- …` lines of the answer's `## Findings` section, and its sentence on the findings held apart (HELD_APART). @param {string} answer */
function findingLines(answer) {
  const lines = answer.split('\n')
  const from = lines.indexOf('## Findings')
  if (from < 0) return []
  const rest = lines.slice(from + 1)
  const end = rest.findIndex(l => l.startsWith('## '))
  return (end < 0 ? rest : rest.slice(0, end)).filter(l => l.startsWith('- ') || HELD_APART.test(l))
}

/** The verdict, the report, the run and the findings of an ended run. @param {Outcome} o @returns {Summary} */
export function summaryOf(o) {
  const text = (/** @type {string} */ k) => (typeof o.result?.[k] === 'string' && o.result[k] ? o.result[k] : null)
  return { verdict: text('verdict') ?? 'INCOMPLETE', report: text('report'), run: text('run'), findings: findingLines(o.answer) }
}

/**
 * What the host's model is told: the answer, or why there is none. The review's answer is its `## Verdict` block, which
 * says itself what did not finish; a triage or an audit that exited non-zero is headed INCOMPLETE, since its answer
 * (a plan file, a report) may otherwise read as finished.
 * @param {Outcome} o @param {Kind} [kind]
 */
export function answerText(o, kind = 'review') {
  const answer = o.answer.trim()
  const said = o.said.slice(-5).join('\n')
  const none = `INCOMPLETE — the craft ${kind} gave no answer (exit ${o.code})${said ? `:\n\n${said}` : ''}`
  if (kind === 'review') return answer || `## Verdict\n\n${none}`
  if (!answer) return `⚠️ ${none}`
  return o.code === 0 ? answer : `⚠️ INCOMPLETE — \`craft ${kind} run\` exited ${o.code}: this ${kind} did not finish.\n\n${answer}`
}

/**
 * The one word a triage's or an audit's end is titled by: `stopped` when the binary stopped it, INCOMPLETE when it
 * exited non-zero or named nothing finished, else the audit's verdict or the triage's `plan ready`.
 * @param {Outcome} o @param {'triage' | 'audit'} kind
 */
export function endOf(o, kind) {
  const r = o.result
  if (r?.['stopped'] != null) return 'stopped'
  if (o.code !== 0 || !r) return 'INCOMPLETE'
  const named = kind === 'audit' ? r['verdict'] : r['plan_file'] && 'plan ready'
  return typeof named === 'string' && named ? named : 'INCOMPLETE'
}
