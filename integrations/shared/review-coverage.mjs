// The telemetry section every engine's report leads with when a record write or read could not be confirmed:
// the review driver (integrations/shared/cli-review-steps.mjs, integrations/shared/cli-review-record.mjs) and the drivers of the triage and the audit (integrations/shared/cli-step-answer.mjs). Pure, so it
// lives in a real module, bundled into the engines and tested on its own.

// A run record is written by the craft binary, run by a service agent when the driver files it, so the write can
// fail while the review itself is perfectly healthy: a binary that was never got, a dead service agent, a
// damaged store. Losing it used to be pure silence, and silence in the store is read as "this review
// was never run" — the permissive default wearing the face of a fact.
// The recorded decision is that this NEVER fails the run (a three-hour review killed by a bookkeeping
// write teaches everyone to ignore the marker); it is reported instead. Returns '' for a healthy run,
// so the marker cannot appear where nothing was lost — a marker that fires on healthy runs is one
// people stop reading, which is the same defect wearing the opposite sign.
// The body speaks about the WRITE, never about the run: it goes on every exit, including those whose
// verdict says nothing was reviewed (dead base resolution, unknown language pin, empty diff), where
// reassurance that "the review ran" would contradict the verdict itself. And it says "could not be
// confirmed", not "did not land": two of the three ways an entry gets here — an abandoned deadline
// (the service agent is NOT cancelled and may still write) and a malformed reply — are compatible with
// a write that succeeded. Certainty we do not have is the same defect with the sign flipped.
// It LEADS the report rather than trailing it: a consumer that truncates (one that clips an
// embedded review report to a few thousand chars) would cut a tail marker off, leaving the silence intact.
// Each line ends up at the head of a human-facing report, and its text is model-authored (a service
// agent quotes back what the binary printed). Flattened and bounded so a reply cannot forge report
// structure — a heading, a verdict line — above the verdict the engine actually computed.
/** What a lost line opens with when the run's record waits in a filing intent retained over a conflicting record: not
 * lost — the store gives it its place once the conflict is cleared as the line says — and not landed either. */
export const RECORD_WAITS = 'the run record (it waits in a conflicting filing intent)'

/** The head of a section with no unconfirmed line: what waits, else what landed without its directory.
 * @param {number} waiting @param {number} landed */
function settledHead(waiting, landed) {
  if (waiting)
    return `This run's record waits in a filing intent retained over a conflicting record, so the store does not list it yet; the line below says where it waits and how to let it land. Read the verdict below for what this run actually did.`
  return `This run's record is in the store, but ${landed} run director${landed === 1 ? 'y' : 'ies'} could not be folded into it, so what those held is not there. Read the verdict below for what this run actually did.`
}

// A line is flattened and cut at 300 characters; a waiting record's is kept to the end of the store's remedy, the jq
// command that lets it land, whose paths the line names before it — the prose after it cut at 300 more, the whole
// line never past 4000 — so the report gives the remedy whole as long as it ends within that ceiling.
/** @param {string} line */
function bounded(line) {
  const flat = line.replace(/[\r\n]+/g, ' ')
  if (!flat.startsWith(RECORD_WAITS)) return flat.slice(0, 300)
  const at = flat.indexOf('`jq ')
  const end = at < 0 ? -1 : flat.indexOf('`', at + 1)
  return flat.slice(0, Math.min(4000, Math.max(300, end + 1 + 300)))
}

/** @param {unknown} lost */
export function telemetryLostSection(lost) {
  const lines = /** @type {unknown[]} */ (Array.isArray(lost) ? lost : []).filter(l => String(l ?? '').trim())
  if (!lines.length) return ''
  // A record that LANDED while its run directory did not is a different fact from a record nobody
  // can find, and counting it under "could not be confirmed" is how a banner earns its way onto the
  // list of things readers skip. The two are counted separately and the heading follows whichever is
  // actually true — the section is still one section, because both mean the store is not the whole
  // story for this run.
  const landed = lines.filter(l => /^the run directory \(the record itself landed\)/.test(String(l)))
  const waiting = lines.filter(l => String(l).startsWith(RECORD_WAITS))
  const unconfirmed = lines.length - landed.length - waiting.length
  const head = unconfirmed
    ? `${unconfirmed} record write(s)/read(s) for this run could not be confirmed, so the run store may be missing or incomplete for it. Read the verdict below — not the store — for what this run actually did.`
    : settledHead(waiting.length, landed.length)
  return [unconfirmed ? `## ⚠️ Telemetry lost` : `## ⚠️ Telemetry incomplete`, head, ...lines.map(l => `- ${bounded(String(l))}`), ``, ``].join('\n')
}

// The loss note of the drivers that keep no other bookkeeping writes: every loss is kept for the
// report, and logged — a landed record under its own prefix, never as a lost one.
/**
 * @param {string[]} lost
 * @param {(line: string) => void} say
 * @returns {(what: string, why: string, landed: boolean) => void}
 */
export function telemetryLossNoter(lost, say) {
  return (what, why, landed) => {
    lost.push(`${what} — ${why}`)
    say(landed ? `⚠️ telemetry: ${why}` : `⚠️ telemetry lost: ${what} — ${why}`)
  }
}
