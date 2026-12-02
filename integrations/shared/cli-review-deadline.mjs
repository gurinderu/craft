// The deadline of a task of the CLI's step protocol (integrations/shared/cli-review-task.mjs), as its plan sets it
// (cli/crates/craft-step/src/claude/plan.rs): one budget per task, armed at its first dispatch and shared by its
// fallback on the default agent. A task whose budget runs out before its agent answers is abandoned and counts as
// dead; the driver says so to the binary, which fails it at once — never handed out again — and never reads an answer
// the agent writes later. The sandbox has no AbortController, so the abandoned agent keeps its harness slot until the
// harness reaps it; and no clock, so the budget is an armed timer (integrations/shared/agent-deadline.mjs).
import { DEADLINE_HIT, makeDeadlineBudget } from './agent-deadline.mjs'

/** A budget as the log names it: minutes, or seconds under one. @param {number} ms @returns {string} */
const budgetText = ms => (ms >= 60000 ? `${Math.round(ms / 60000)}min` : `${Math.max(1, Math.round(ms / 1000))}s`)

/**
 * @typedef {{ hit: Promise<unknown>, fired: boolean, sent: number, total: () => number, floor: number, belowFloor: () => boolean, dispose: () => void }} Cut
 *   one task's budget: whether a dispatch lost the race to it, how many dispatches it covered, and whether what is
 *   left is under the plan's floor, below which a fallback is not launched
 */

/** The budget of a task's plan. @param {{ deadlineMs: number, floorMs: number }} plan @returns {Cut} */
export function taskCut(plan) {
  const wait = makeDeadlineBudget(plan.deadlineMs, { floorMs: plan.floorMs })
  return { hit: wait.hit, fired: false, sent: 0, total: wait.total, floor: plan.floorMs, belowFloor: wait.belowFloor, dispose: wait.dispose }
}

/** What a dispatch under its budget comes back as when it was not sent: too little of the budget was left. */
export const FLOOR_SKIPPED = { craftFloorSkipped: true }

/**
 * `dispatch` raced against the budget its options carry (`cut`, stripped before the dispatch): its answer, or
 * DEADLINE_HIT when the budget ran out first, the cut marked fired. A second dispatch under the same budget (the
 * fallback) is not sent once what is left is under the floor: it would time out before it could answer, so it comes
 * back FLOOR_SKIPPED, said in the log.
 * @template {{ cut?: Cut, label?: string }} O
 * @param {(prompt: string, opts: Omit<O, 'cut'>) => Promise<unknown>} dispatch
 * @param {(message: string) => void} [logLine]
 * @returns {(prompt: string, opts: O) => Promise<unknown>}
 */
export function deadlined(dispatch, logLine = () => {}) {
  return async (prompt, opts) => {
    const { cut, ...rest } = opts
    if (!cut) return dispatch(prompt, rest)
    if (cut.sent > 0 && cut.belowFloor()) {
      logLine(
        `⏱️ task agent '${opts.label || '?'}' returned no result with less than the ${Math.round(cut.floor / 1000)}s floor left of its ${Math.round(cut.total() / 1000)}s deadline budget — NOT re-dispatching (a second attempt would time out before it could answer); treated as a dead agent`,
      )
      return FLOOR_SKIPPED
    }
    cut.sent++
    const got = await Promise.race([dispatch(prompt, rest), cut.hit])
    if (got === DEADLINE_HIT) cut.fired = true
    return got
  }
}

/** Whether `got` is a deadline fire. @param {unknown} got @returns {boolean} */
export const deadlineFired = got => got === DEADLINE_HIT

/** The log line of a task abandoned at its deadline. @param {string} label @param {Cut} cut @returns {string} */
export const abandonedLine = (label, cut) =>
  `⏱️ task agent '${label || '?'}' exhausted its ${budgetText(cut.total())} budget with no response — abandoning the wait (one budget for the task, spent by the fire, so it is not re-dispatched; treated as a dead agent: the binary is told it was abandoned, fails it at once and reads no later answer)`
