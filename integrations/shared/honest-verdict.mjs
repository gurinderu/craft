// The one rule every verdict of a review engine passes through before it is filed or shown: an
// Approve is a claim about what was NOT found, so it holds only over what ran. When any dispatched
// lens, verifier or dimension died, returned nothing or was not run, the verdict is INCOMPLETE,
// never Approve; a Block or Warning stays (its findings were made) and carries the (INCOMPLETE)
// marker (realm @nick/craft, node #299). Pure: no agent, no log, no workflow state. Imported by the run-record
// writer (integrations/shared/craft-log-run.mjs, integrations/shared/record-parts-recover.mjs).

export const GREEN_WORD = /^\s*(?:Approve|Healthy|Clean)\b/i

/** @param {unknown} notRun @returns {string[]} */
export function notRunList(notRun) {
  return (Array.isArray(notRun) ? notRun : []).map(n => String(n ?? '').trim()).filter(Boolean)
}

/**
 * The verdict a run may claim: unchanged when nothing failed to run; INCOMPLETE in place of a green
 * one; a red one marked ` (INCOMPLETE)` once.
 * @param {unknown} verdict the verdict over the findings, suffix included or not
 * @param {unknown} notRun what did not run (any entry counts)
 * @returns {string}
 */
export function honestVerdict(verdict, notRun) {
  const v = String(verdict ?? '').trim()
  if (!notRunList(notRun).length) return v
  if (!v || GREEN_WORD.test(v)) return 'INCOMPLETE'
  return /INCOMPLETE/i.test(v) ? v : `${v} (INCOMPLETE)`
}
