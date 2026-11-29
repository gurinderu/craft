// An agent that failed on the account's usage limit is not a one-off death: every dispatch after it
// fails the same way until the limit resets, so a run that keeps dispatching spends the rest of its
// agents on calls that cannot answer and then reports over them (realm @nick/craft, nodes #298, #299).
// A driver stops at the first such failure it can SEE: a thrown error, or a short text answer. Under an
// account limit agent() usually carries no text at all, it resolves null like any dead agent (node #300).
// Imported by the review driver (integrations/shared/cli-review-limit.mjs) and the run-record writer
// (integrations/shared/craft-log-run.mjs).
//
// Only an ACCOUNT limit with a reset stops a run — and a sustained rate limit, the one known by its
// own words, "Claude Max rate limit reached" (realm @nick/craft, node #715). A transient rate limit
// (429, "try again") is an ordinary death that the engines' re-dispatch already handles, so it is
// deliberately not matched. Only an error's text, or an answer short enough to be one, is read: a
// report or a finding may well talk about limits, and reading those would stop a healthy run.

export const LIMIT_ANSWER_MAX = 400
export const LIMIT_PATTERNS = [
  /\bhit your (?!rate\b)(?:[\w-]+ )?limit\b/i,
  /\b(?:usage|weekly|daily|monthly|session|5-hour) limit\b[^\n]*\b(?:reached|resets?)\b/i,
  /\breached (?:your|the) (?:\w+ )?usage limit\b/i,
  // Known by its words alone — the host's not-retryable flag is no pattern (realm @nick/craft,
  // node #715).
  /\bClaude Max rate limit reached\b/i,
]

/**
 * The usage/rate-limit message in a failure's text, trimmed to one line, or '' when the text is not one.
 * @param {unknown} text an error message, or an agent's text answer
 * @returns {string}
 */
export function usageLimitText(text) {
  const s = String(text ?? '')
  if (!s.trim()) return ''
  const line = s
    .split('\n')
    .map(l => l.replace(/\s+/g, ' ').trim())
    .find(l => LIMIT_PATTERNS.some(p => p.test(l)))
  return line ? line.slice(0, 200) : ''
}

/** @param {unknown} e @returns {string} */
export function errorText(e) {
  return String((e && typeof e === 'object' && 'message' in e ? /** @type {{ message?: unknown }} */ (e).message : e) ?? '')
}
