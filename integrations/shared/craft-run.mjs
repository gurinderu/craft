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
import { delegation } from './craft-run-delegation.mjs'
import { RESULT, START, advance, eventOf } from './craft-run-events.mjs'

/** The wrapper beside this plugin's integrations/shared/. */
export const WRAPPER = path.join(path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..'), 'bin', 'craft')

/** @typedef {import('./craft-run-events.mjs').Kind} Kind */
/** @typedef {import('./craft-run-events.mjs').ReviewEvent} ReviewEvent */
/** @typedef {import('./craft-run-events.mjs').Progress} Progress */
/** @typedef {import('./craft-run-delegation.mjs').RunTask} RunTask */
/** @typedef {{ code: number, answer: string, result: ReviewEvent | null, said: string[], progress: Progress }} Outcome  said: the stderr lines that were no event (the wrapper's own failure) */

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

/** How long a process asked to stop may take to file its unfinished run before it is killed. */
const STOP_MS = 60_000

/**
 * Asks `child` to end once `stop` aborts, its tasks given up by `giveUp`; the returned function stops listening.
 * @param {import('node:child_process').ChildProcess} child @param {AbortSignal | undefined} stop @param {() => void} giveUp @param {number} stopMs
 */
function stopped(child, stop, giveUp, stopMs) {
  /** @type {ReturnType<typeof setTimeout> | undefined} */
  let late
  const ask = () => {
    child.kill('SIGTERM')
    giveUp()
    late = setTimeout(() => child.kill('SIGKILL'), stopMs)
  }
  if (stop?.aborted) ask()
  else stop?.addEventListener('abort', ask, { once: true })
  return () => {
    clearTimeout(late)
    stop?.removeEventListener('abort', ask)
  }
}

/**
 * The run of `kind` (the review unless named) to its end. `onProgress` hears each change; an abort of `signal` stops
 * the process and rejects. An abort of `stop` asks the process to stop and still waits for its answer, which names the
 * resume (killed when it does not end in `stopMs`). `onTask`, when given, runs each task the binary delegates.
 * @param {{ kind?: Kind, backend: string, args: string[], cwd: string, env?: NodeJS.ProcessEnv, signal?: AbortSignal, stop?: AbortSignal, onProgress?: (p: Progress) => void, onTask?: RunTask, wrapper?: string, stopMs?: number }} o
 * @returns {Promise<Outcome>}
 */
export function runCraft({
  kind = 'review',
  backend,
  args,
  cwd,
  env = process.env,
  signal,
  stop,
  onProgress = () => {},
  onTask,
  wrapper = WRAPPER,
  stopMs = STOP_MS,
}) {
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
    const unlisten = stopped(child, stop, () => tasks?.stop(), stopMs)
    child.on('error', e => {
      unlisten()
      tasks?.stop()
      reject(e)
    })
    child.on('close', code => {
      unlisten()
      take(out.rest)
      tasks?.stop()
      resolve({ code: code ?? 1, answer: out.answer, result: out.result, said: out.said, progress: out.progress })
    })
  })
}
