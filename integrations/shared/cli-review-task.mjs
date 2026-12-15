// A task of the CLI's step protocol run in Claude Code (integrations/shared/cli-review-steps.mjs): what its agent is
// told, and its run by the launch plan the binary hands it (cli/crates/craft-step/src/claude/plan.rs; realm
// @nick/craft, node #841) — the agent and model, the deadline (integrations/shared/cli-review-deadline.mjs) and the
// fallback. The driver keeps no policy of its own: it runs the plan and says what it saw of each run, and the binary
// decides what that means (the degraded notes, the tasks abandoned, the agents that could not launch).
import { FLOOR_SKIPPED, abandonedLine, deadlined, deadlineFired, taskCut } from './cli-review-deadline.mjs'
import { shq } from './plugin-script.mjs'
import { visible } from './visible-text.mjs'

/** @typedef {import('./cli-review-step.mjs').Task} Task @typedef {import('./cli-review-step.mjs').Plan} Plan @typedef {import('./cli-review-steps.mjs').Sandbox} Sandbox */
/** @typedef {{ label?: string, phase?: string, model?: string, agentType?: string, cut?: import('./cli-review-deadline.mjs').Cut }} TaskOpts  a task dispatch's options, its deadline stripped before agent() */
/**
 * @typedef {{ id: string, on: 'named' | 'default', agent?: string, got?: 'answered' | 'empty' | 'threw' | 'deadline' | 'skipped', said?: string }} Observation
 *   one run of one task: on the plan's agent or the default one, the agent it ran as or stood in for, and how it came
 *   back — none yet while it runs (a fallback, said as it begins); `said` what a throw said
 */
/** @typedef {{ got: unknown } | { threw: unknown } | { deadline: true }} Outcome */

/**
 * How much of a throw an observation carries, in code points: the binary quotes 160 UTF-16 units of it and reads
 * whether it says the agent's type is missing, which Claude Code says first.
 */
const SAID_MAX = 200

/**
 * What a task's agent is told: its prompt, schema and answer are files it reads and writes itself. The file is the
 * whole task, over anything an agent's own instructions add (a reviewer agent's gate, verdict and run record), and the
 * answer file is the only output: an agent without a Write tool writes it through Bash. The harness tells a Workflow
 * agent that only its final report reaches its caller, so an agent may hand its JSON back there and write no file,
 * again on each retry; the text says that report is never read (realm @nick/craft, node #894).
 * @param {Task} t @returns {string}
 */
const taskPrompt = t =>
  `Read the file ${t.promptFile} and do exactly what it says: it is your whole task — run no gate, give no verdict and write no run record of your own beyond what it asks. When done, write your final answer as JSON matching the schema in ${t.schemaFile} to ${t.answerFile} (create the directory if needed) and nothing else — without a Write tool, through Bash with a quoted heredoc: \`cat > ${shq(t.answerFile)} <<'JSON'\` — then reply with the single word done. That file is the only answer read: an answer in your reply or in the final report you hand back (SubagentHandback) is never read, so write the file first, then hand back only the word done.`

/**
 * What a fallback's agent is told beside the task: it is the task's second run, and the time limit its prompt file
 * names (craft_step::limit) counts from the first run's start, so less of it is left. With no clock in the sandbox
 * (integrations/shared/agent-deadline.mjs) what is left is not known, only that it is less.
 * @param {Task} t @returns {string}
 */
const fallbackPrompt = t => {
  const limitMinutes = Math.max(1, Math.round(t.plan.deadlineMs / 60000))
  return `${taskPrompt(t)} You are this task's second run, after its first agent gave no answer: its time limit of ${limitMinutes} minutes counts from that first run's start, so less than ${limitMinutes} minutes are left to you.`
}

/** A code point that is half a pair, standing alone. @param {string} c */
const lone = c => c.length === 1 && c >= '\ud800' && c <= '\udfff'

/**
 * A throw's text, as an observation carries it: its whitespace folded as the binary quotes it, cut at a code point —
 * never inside a pair — and a lone half of one replaced, so the JSON it travels in is one the binary reads.
 * @param {unknown} e @returns {string}
 */
const saidOf = e =>
  Array.from(String(e).split(/\s+/).filter(Boolean).join(' '))
    .slice(0, SAID_MAX)
    .map(c => (lone(c) ? '\ufffd' : c))
    .join('')

// The agent a task's plan names, launched by that name: the binary planned it — one of this plugin's agents under its
// prefix, or a consumer repository's own (cli/crates/craft-step/src/claude/plan.rs) — marked for the launch-name check,
// cli/xtask/src/workflows/launch.rs (realm @nick/craft, nodes #295, #841). Not the bare `return name`, which esbuild's
// syntax minifier would inline and the mark with it.
/** @param {unknown} name  the agent's name, as the binary's JSON gave it @returns {string} */
function plannedAgentType(name) {
  return String(name)
}

/** A run's answer, or its throw raised. @param {Outcome} r @returns {unknown} */
function outcomeOf(r) {
  if ('threw' in r) throw r.threw
  return 'got' in r ? r.got : null
}

/**
 * The task runner of one run: each task on its plan's agent and model, racing its plan's deadline, one budget shared by
 * its fallback. An agent that answers nothing or throws is re-run once on the default agent when the plan has a
 * fallback, unless `stopped()` (the run dispatches no more work: a null stays null, a throw is raised); a plan with
 * none (a consumer repository's own agent) leaves no answer, a throw logged. A fallback is not launched into less of
 * the deadline than the plan's floor; a run past the deadline is abandoned and never re-run. A default-agent run in
 * place of the plan's agent — a fallback, or a plan that stands in from the start — is said as it begins, and `arose`
 * called when the plan says that run is weaker, so the driver can keep it in the run before the round's submit
 * (integrations/shared/cli-step-noted.mjs). `observed()`: what was seen so far, in the order seen; `take()` the same,
 * forgotten.
 * @param {Sandbox} sb @param {() => boolean} [stopped] @param {() => void} [arose]
 * @returns {{ run: (t: Task) => Promise<unknown>, observed: () => Observation[], take: () => Observation[] }}
 */
export function taskRunner(sb, stopped = () => false, arose = () => {}) {
  /** @type {(prompt: string, opts: TaskOpts) => Promise<unknown>} */
  const dispatch = deadlined((p, o) => sb.agent(p, o), sb.log)
  /** @type {Observation[]} */
  let seen = []
  /** A run said, in place of what was said of it before. @param {Observation} o */
  const observe = o => {
    const at = seen.findIndex(x => x.id === o.id && x.on === o.on)
    if (at < 0) seen.push(o)
    else seen[at] = o
  }
  /**
   * One run of `t`, said once it came back; `prompt` what its agent is told, the task's own by default.
   * @param {Task} t @param {'named' | 'default'} on @param {string | undefined} as @param {TaskOpts} opts @param {string} [prompt] @returns {Promise<Outcome>}
   */
  async function attempt(t, on, as, opts, prompt = taskPrompt(t)) {
    const at = { id: t.id, on, ...(as === undefined ? {} : { agent: as }) }
    try {
      const got = await dispatch(prompt, opts)
      if (deadlineFired(got)) {
        observe({ ...at, got: 'deadline' })
        return { deadline: true }
      }
      if (got === FLOOR_SKIPPED) {
        observe({ ...at, got: 'skipped' })
        return { got: null }
      }
      observe({ ...at, got: got == null ? 'empty' : 'answered' })
      return { got }
    } catch (e) {
      observe({ ...at, got: 'threw', said: saidOf(e) })
      return { threw: e }
    }
  }
  /** The default agent runs `t` in place of `name`: said before it runs. @param {Task} t @param {string} name */
  const standIn = (t, name) => {
    observe({ id: t.id, on: 'default', agent: name })
    if (t.plan.fallback === 'default-degraded') arose()
  }
  /** @param {Task} given */
  async function run(given) {
    // Its label, which names a directory or a file the reviewed repository chose, spelled before any log or agent
    // label shows it, as the binary spells it (realm @nick/craft, node #884).
    const t = { ...given, label: visible(given.label) }
    const cut = taskCut(t.plan)
    try {
      const got = await runOn(t, cut)
      if (!cut.fired) return got
      sb.log(abandonedLine(t.label, cut))
      return null
    } finally {
      // The armed timer outlives the answer otherwise, holding the run open for the whole deadline.
      cut.dispose()
    }
  }
  /** @param {Task} t @param {import('./cli-review-deadline.mjs').Cut} cut */
  function runOn(t, cut) {
    const p = t.plan
    /** @type {TaskOpts} */
    const opts = { label: t.label, phase: 'Agents', ...(p.model === null ? {} : { model: p.model }), cut }
    return p.agent === null ? onDefault(t, opts) : onNamed(t, p.agent, opts)
  }
  /** A task its plan puts on the default agent, in place of the agent it names or of itself. @param {Task} t @param {TaskOpts} opts */
  async function onDefault(t, opts) {
    const instead = t.plan.fallback === 'none' ? undefined : t.plan.insteadOf
    if (instead !== undefined) standIn(t, instead)
    return outcomeOf(await attempt(t, 'default', instead, opts))
  }
  /** A task on its plan's agent `name`. @param {Task} t @param {string} name @param {TaskOpts} opts */
  async function onNamed(t, name, opts) {
    const named = await attempt(t, 'named', name, { ...opts, agentType: plannedAgentType(name) })
    if ('deadline' in named) return null
    if ('got' in named && named.got != null) return named.got
    if (t.plan.fallback === 'none') {
      if ('threw' in named) sb.log(`⚠️ task agent '${t.label}' on ${name} threw: ${saidOf(named.threw).slice(0, 160)} — its plan has no fallback`)
      return null
    }
    return stopped() ? outcomeOf(named) : fallBack(t, name, named, opts)
  }
  /**
   * The plan's fallback: the task once more on the default agent, after `name` answered nothing or threw.
   * @param {Task} t @param {string} name @param {Outcome} named @param {TaskOpts} opts
   */
  async function fallBack(t, name, named, opts) {
    const failed = 'threw' in named ? `threw (${saidOf(named.threw).replace(/\s+/g, ' ').slice(0, 160)})` : 'returned no result'
    sb.log(`⚠️ task agent '${t.label}' on ${name} ${failed} — re-running it once on the default agent type, as its plan falls back`)
    standIn(t, name)
    const fell = await attempt(t, 'default', name, opts, fallbackPrompt(t))
    // After a null, a fallback that throws leaves the task as the plan's agent left it.
    if (!('threw' in fell) || 'threw' in named) return outcomeOf(fell)
    sb.log(`⚠️ task agent '${t.label}' on the default agent type threw (${saidOf(fell.threw).slice(0, 160)}) — keeping what ${name} answered`)
    return null
  }
  const take = () => {
    const out = seen
    seen = []
    return out
  }
  return { run, observed: () => [...seen], take }
}
