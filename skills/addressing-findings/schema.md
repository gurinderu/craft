# Unified finding schema

One schema for both sources. The first four fields are a craft report's finding fields
(`severity · title · location · detail`), so a craft review or audit report maps onto this schema
**mechanically**; the rest are what the fix side needs.

```
{
  stable_id,      // source::location::title — durable identity (dedup, ledger, idempotent re-runs);
                  //   a PR thread's finding adds ::thread_id, whatever else the batch holds
  source,         // "review" | "audit" | "adversarial-review" | "rust-reviewer" | "nix-review" | "github-pr" | "report" | ...
  severity,       // Critical | High | Medium | Low | Info   (same vocabulary as craft's reports)
  title,          // short "what"
  location,       // "file:line" | "crate/module" | "PR-level" | "" (may be absent)
  detail,         // "why"
  proposed_fix,   // optional — the fix direction from the source, if any
  thread_id,      // optional — GitHub review thread id (for loop closure)
}
```

After triage each finding carries a **compact** result (kept small so the ordering/plan step
doesn't blow up on a large PR):

```
{ stable_id, verdict, reason, fix_pointer }
// verdict ∈ accept | reject | defer | needs-decision   (conflict is assigned later, when all
//   findings are visible together)
// fix_pointer = owning topic skill or rubric file + one-line direction (NOT the full proof text); empty unless accept
```

## Per-source mapping

**craft agent / review or audit report** — each report finding already has
`severity · title · location · detail`; copy them verbatim. `source` = the engine the report names
(or the specific agent, e.g. `rust-reviewer`; `report` when it names none). `proposed_fix` / `thread_id` empty.

**GitHub PR review thread** — from the GraphQL `reviewThreads` gather (→ [github.md](github.md),
"Gather PR comments"): `title` = a short summary of the thread's first comment, `location` =
`<path>:<line>`, `detail` = the first comment's `body`, `thread_id` = the thread node `id` (used to
resolve the thread in step 8; reply uses `comments[0].databaseId`), `severity` = best estimate,
`source` = `github-pr`. Skip threads where `isResolved` or `isOutdated` is true.

## Triage ledger

A persisted artifact (e.g. `triage-ledger.json` next to the plan) — one entry per finding keyed
by `stable_id` with its final verdict + one-line reason, and `sifted: true` on a row the sift set
aside before validation (a repeat, a record's answer); a repeat's row also carries `repeat_of`, the
`stable_id` of the copy it was collapsed onto and judged with. Read it at the start of a re-run so
already-`reject`/`defer`/`needs-decision` findings are carried, not re-litigated, and so the
re-review loop can tell a recurring finding from a new one — except a `sifted` row: the sift
decides it again from the memory as it stands now, and no decision is recorded for it. A ledger
written before a thread's id carried `::thread_id` keeps its row under the plain id: that row
carries onto the thread's finding only while no other finding of the batch shares the plain id,
never one old verdict onto two threads.

## Review-ledger record

A **different** artifact from the triage ledger above — the shared contract between the `craft:review`
workflow and this fix loop. The triage ledger is this skill's, keyed by `stable_id`; the
review-ledger record is the engine's per-run JSON, keyed by `fp`. Don't conflate them.

Path/shape: `~/.craft/runs/<ts>-workflow-review.json`, keyed by `project + branch`, with top-level
`branch` / `head` / `round` plus a `ledger` array of:

```
{
  fp,           // engine fingerprint — the join key this fix loop matches on
  file, line, symbol,
  severity, tier,
  disposition,  // open | closed | rejected | justified | deferred | covered
  source, ruleId, title, why,
  deferral,     // optional, engine-written: { id, reason, who, when, link, commit, pulls?, scope? } of the question
                // that set a `deferred` row aside — never written or edited by this fix loop
}
```

A `deferred` row is carried across rounds only while it has a `deferral`. A row this fix loop marks
`deferred` has none: the next round checks it like any open finding, and the engine sets it aside
again when it recalls the open question recorded for it (→ SKILL.md, "Project memory").

A `covered` row is engine-written: a project rule covered the finding in that round. It is not a
dismissal — the next round checks it like any open finding and applies the recalled rules again, so a
rule withdrawn since brings the finding back. This fix loop never writes `covered`.

**Two writer roles.** The `review` engine writes the findings + `tier` (and may auto-set `closed`
when it later confirms a fix); this fix-loop skill writes the human-sourced dispositions
`rejected` / `justified` / `deferred` / `closed` (→ SKILL.md, "Writing dispositions to the review
ledger"). Match a fix-loop finding to a ledger entry by `fp` when present, else by
`file` + `ruleId` + a title match.

`justified` has no triage-verdict source — unlike `rejected` (← `reject`) and `deferred`
(← `defer`), it is set **only here**, when a finding is kept-with-justification in the PR body
rather than fixed.
