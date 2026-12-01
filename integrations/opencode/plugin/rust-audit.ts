// Mirrors workflows/rust-audit.js (slim port): scout → fan out the agent dimensions (Miri only if
// unsafe) plus the whole-project tool dimensions (crate-decomposition, semver, build-matrix, deps,
// unused-crates, tests-cov, on the default session model) → synthesize. The Claude-Code-only
// review engine (the craft CLI driven through Claude Code's Workflow tool) has no opencode equivalent, so the "review" dimension is a single-pass
// rust-reviewer (no per-crate / inter-crate-contract fan-out); see integrations/opencode/README.md parity caveats.
import type { Host } from './host.ts'
import { fanOut, runAnswering } from './orchestrator.ts'
import { auditRubric, type AuditJob } from './rubric.ts'
import { auditSynthesisInput, buildAuditRecord, hasVerdictLine, reportOfRecord, writeRecord, EVIDENCE_MARKER } from './run-record.mjs'

// Every dimension — and the synthesis — ends with ONE machine-readable line from a closed
// vocabulary. run-record.mjs's parseVerdict() reads the LAST such line, which is what keeps a
// quoted instruction or an emphasised adjective from deciding the verdict. Written as a placeholder
// (`VERDICT: X`) on purpose: a literal example line here could be echoed back as the final line.
const VERDICT_RULE =
  '\n\nFINALLY, after everything else, end your report with ONE line on its own, in exactly this ' +
  'form: `VERDICT: X` — where X is exactly one of the four tokens APPROVE, WARNING, BLOCK, ' +
  'INCOMPLETE (uppercase, no other wording). Use INCOMPLETE when nothing was actually checked — ' +
  'the tooling was absent, or nothing executed — never APPROVE in that case: an APPROVE is a claim ' +
  'about what was not found, and it only holds over what was actually looked at. Map any ' +
  'domain-specific rating you used above onto these four (Healthy/Clean → APPROVE, Concerns → ' +
  'WARNING, At-risk/UB-found → BLOCK). Write nothing after that line — it is machine-read.'

// Invariant #53 for the six TOOL dimensions: they have no agent rubric to carry it (they run on the
// default session model), so the prompt itself must ask for the positive proof of work that
// buildAuditRecord's evidence gate reads. Emitted BEFORE the final VERDICT line (VERDICT_RULE says
// write nothing after that). The four AGENT dimensions carry the same requirement through their
// opencode/agents/*.md rubrics instead, so they do not repeat it here. The marker is built from
// EVIDENCE_MARKER — the SAME constant buildAuditRecord's gate reads — so the marker the prompt tells
// the tool dimensions to write and the marker the gate looks for cannot drift (a test in
// run-record.test.mjs pins this). (realm @nick/craft, node #53)
const EVIDENCE_RULE =
  ` Before the final verdict line, emit ONE line beginning \`${EVIDENCE_MARKER}\` naming the exact commands you ` +
  `ran and files you read this pass (never invented) — a passing verdict with an empty \`${EVIDENCE_MARKER}\` ` +
  `line is treated as INCOMPLETE, not trusted.`

async function scout(ctx: Host, base?: string): Promise<{ baseRef: string; hasUnsafe: boolean }> {
  let baseRef = base ?? ''
  if (!baseRef) {
    for (const c of ['git merge-base HEAD origin/main 2>/dev/null', 'git merge-base HEAD main 2>/dev/null', 'git rev-parse HEAD~1 2>/dev/null']) {
      baseRef = await ctx.sh(c)
      if (baseRef) break
    }
  }
  // ctx.sh() returns "" on both "no matches" and "shell/command failed". Append a marker that only
  // prints if the shell actually ran, so we can mirror workflows/rust-audit.js's `?? true`
  // fail-safe: when unsafe-detection does not resolve, run Miri anyway.
  const probe = await ctx.sh(`grep -rlE "\\bunsafe\\b" --include='*.rs' . 2>/dev/null | head -n1; echo "__scout_ok__"`)
  const ranOk = probe.includes('__scout_ok__')
  const hasMatch = probe.replace('__scout_ok__', '').trim().length > 0
  return { baseRef, hasUnsafe: hasMatch || !ranOk }
}

export async function runRustAudit(ctx: Host, args: { base?: string }): Promise<string> {
  const { baseRef, hasUnsafe } = await scout(ctx, args.base)
  const diffNote = baseRef
    ? `Diff base: \`${baseRef}\`.`
    : 'There is no clean base ref — review uncommitted changes, or the most recent commit if the tree is clean.'

  const jobs: AuditJob[] = [
    {
      label: 'review',
      agent: 'rust-reviewer',
      skills: ['rust-review', 'rust-testing', 'review-rules'],
      prompt: `Review the Rust diff for mergeability using the rust-review rubric. ${diffNote} Report every finding with severity and confidence (coverage, not filtering), then your Approve/Warning/Block verdict.${VERDICT_RULE}`,
    },
    {
      label: 'architecture',
      agent: 'rust-architecture-reviewer',
      skills: ['rust-architecture-review'],
      prompt: `Audit the architecture of this whole Rust project: build the crate/module dependency graph and judge it in both directions (layer leaks/god modules vs ghost abstractions/over-layering). Return your Healthy/Concerns/At-risk rating and findings. If the graph could not be built at all — no manifest is readable and \`cargo metadata\` does not run — nothing was judged: return verdict "INCOMPLETE (not run)" naming what was missing, NOT Healthy.${VERDICT_RULE}`,
    },
    {
      label: 'security',
      agent: 'rust-security-scanner',
      skills: ['rust-security'],
      prompt: `Run the Rust security toolchain (cargo-audit, cargo-deny, cargo-geiger, semgrep — whatever is installed) and consolidate into a severity-ranked verdict and findings. Note any absent tools. If NONE of the tools is installed, so nothing was actually scanned, return verdict "INCOMPLETE (not run)" and name the missing tools — a scan that ran nothing is not an Approve.${VERDICT_RULE}`,
    },
  ]
  if (hasUnsafe) {
    jobs.push({
      label: 'miri',
      agent: 'rust-miri',
      skills: ['rust-unsafe'],
      prompt: `This workspace contains unsafe code. Run its tests under Miri and report any undefined behavior against the rust-unsafe rubric. Return a Clean / UB-found verdict, or "INCOMPLETE (not run)" if the nightly toolchain or miri itself is unavailable so nothing was executed under Miri — an unrun Miri is NOT Clean. Return findings.${VERDICT_RULE}`,
    })
  }

  // Whole-project tool dimensions — no dedicated agent (run on the default session model). Each runs
  // its tools, interprets, and degrades gracefully: a missing tool is an intentional skip, never a
  // failure — but a skip reports `INCOMPLETE (not run)`, not Approve. Approve stays reserved for
  // "the tool ran and found nothing"; a reader of the dimension table must be able to tell those
  // two apart.
  jobs.push(
    {
      label: 'crate-decomposition',
      skills: ['rust-ecosystem'],
      agent: '',
      prompt: `Judge this Rust workspace's crate boundaries: recommend where code should be EXTRACTED into its own crate, or where an over-split crate should be MERGED back (build on the workspace graph from \`cargo metadata --locked --format-version 1\`; if \`--locked\` refuses (Cargo.lock missing or stale), read it from \`cargo metadata --no-deps --format-version 1\` instead, which does not resolve dependencies and so never writes Cargo.lock; never run it without one of those two flags). For each recommendation give the DRIVER, the BOUNDARY, and the HOW. Recommend only — do not move code. Load the rust-ecosystem skill (crate-extraction). Return a Healthy/Concerns/At-risk verdict and findings.${EVIDENCE_RULE}${VERDICT_RULE}`,
    },
    {
      label: 'semver',
      skills: ['rust-ecosystem'],
      agent: '',
      prompt: `Check public-API semver compatibility across PUBLISHED crates: run \`cargo semver-checks check-release\` if installed. If cargo-semver-checks is absent, say so and return verdict "INCOMPLETE (not run)" with a one-line note naming what was missing — do NOT fail, and do NOT return Approve: nothing was checked. If the tool IS available but there is no published library crate to check, that is a real, complete answer — return "Approve" with a note that the workspace publishes no library. Load the rust-ecosystem skill. Report breaking changes vs the published baseline as findings.${EVIDENCE_RULE}${VERDICT_RULE}`,
    },
    {
      label: 'build-matrix',
      agent: '',
      prompt: `Check the build across feature combinations and the MSRV. If \`cargo-hack\` is installed: \`cargo hack check --feature-powerset --no-dev-deps\`, plus \`cargo check --no-default-features\` and \`cargo check --all-features\`. For MSRV read \`rust-version\` from Cargo.toml and run \`cargo hack --rust-version check\`. Skip any absent tool/toolchain with a note. If NOTHING could run, return verdict "INCOMPLETE (not run)" naming what was missing — do NOT fail, and do NOT return Approve: no feature combination was actually built. Return "Approve" only if at least one check ran and passed. Report failing feature combinations or MSRV breakage as findings.${EVIDENCE_RULE}${VERDICT_RULE}`,
    },
    {
      label: 'deps',
      skills: ['rust-ecosystem'],
      agent: '',
      prompt: `Audit dependency HYGIENE (distinct from security vulns/licenses): \`cargo tree -d\` (duplicate/conflicting versions) and \`cargo outdated\` (out-of-date deps). Do NOT check unused dependencies here — the unused-crates dimension owns that. Skip any absent tool with a note — do NOT fail; but if NEITHER tool is installed, so no dependency hygiene was actually inspected, return verdict "INCOMPLETE (not run)" naming the missing tools rather than "Approve". Load the rust-ecosystem skill. Report duplicates and notably out-of-date deps as findings.${EVIDENCE_RULE}${VERDICT_RULE}`,
    },
    {
      label: 'unused-crates',
      agent: '',
      prompt: `Find UNUSED crates in two classes, then VERIFY each before reporting: (a) ORPHAN workspace members — members that NO other workspace member depends on, excluding binaries and published libraries (from \`cargo metadata --locked --format-version 1\`; if \`--locked\` refuses (Cargo.lock missing or stale), read it from \`cargo metadata --no-deps --format-version 1\` instead, which does not resolve dependencies and so never writes Cargo.lock; never run it without one of those two flags); (b) UNUSED dependencies — \`cargo machete\` (or \`cargo +nightly udeps\` if absent). For EACH candidate, try HARD to prove it IS used (cfg/feature-gated, macro-only, re-exported, build.rs, dev/bench/example usage, bin/published status) before accepting it; default to "used" when uncertain (recommending deletion of live code is the costly error). Skip any absent tool with a note — do NOT fail. \`cargo metadata\` alone answers class (a), so it is enough to run: if the graph loads and there are no orphan members, that is a real "Approve". But if \`cargo metadata\` itself does not run, so NOTHING was inspected, return verdict "INCOMPLETE (not run)" naming what was missing — not "Approve". Report ONLY verified-unused crates/deps as findings (severity Medium).${EVIDENCE_RULE}${VERDICT_RULE}`,
    },
    {
      label: 'tests-cov',
      skills: ['rust-testing'],
      agent: '',
      prompt: `Assess test effectiveness and docs: \`cargo llvm-cov --summary-only\` if cargo-llvm-cov is installed; build docs cleanly (\`cargo doc --no-deps\`, flag broken intra-doc links) and run doctests (\`cargo test --doc\`). Skip any absent tool with a note — do NOT fail; but if NONE of them ran (no coverage tool, no doc build, no doctests), return verdict "INCOMPLETE (not run)" naming the missing tools rather than "Approve" — nothing was measured. Load the rust-testing skill. Report low-coverage hotspots, broken doc links, and failing doctests as findings.${EVIDENCE_RULE}${VERDICT_RULE}`,
    },
  )

  // Asked of EVERY dimension in one place rather than repeated per job: every prompt above ends with
  // VERDICT_RULE, so carrying that line is what it means for any of them to have answered. Attaching
  // it per job would be ten chances to forget one, and the one forgotten is the one that reports
  // Approve on a dead session. The predicate comes FROM the parser that will later read the same
  // line, so the gate and the reader cannot disagree about what an answer looks like.
  // Each check's rubric is looked up for that check alone: one that needs none starts at once, and a lookup that stalls
  // or fails leaves only the checks that depend on it not run.
  const results = await fanOut(
    ctx,
    jobs.map(j => auditRubric(j).then(r => ('prompt' in r ? { ...r, answered: hasVerdictLine, requires: 'VERDICT: line' } : r))),
  )

  // Synthesize through a fresh child session (no agent → the session's default model/persona).
  // The blob and the coverage buckets come from auditSynthesisInput — the SAME evidence gate
  // buildAuditRecord reads (run-record.mjs), so the report a human sees and the record the store keeps
  // cannot disagree about which dimension was demoted for showing no work (node #53). Each dimension's
  // header carries its GATED verdict: a self-reported green with no `Evidence:` line reads as its demoted
  // INCOMPLETE here, not as a clean green. A dispatcher-detected death and a dimension's own not-run
  // self-report are the same fact to a reader — both surface as `INCOMPLETE (not run)`.
  const { blob, notRun, couldNotRun, noEvidence, rubricNotRead } = auditSynthesisInput(results)
  // The blob ends with whatever VERDICT: line the LAST dimension wrote — commonly APPROVE. Handing
  // it over as the report when synthesis dies therefore hands the reader an approval nobody made.
  // The run record was already safe (worst-wins over dimensions); the text a human reads was not.
  const unsynthesized = (why: string) =>
    `## ⚠️ INCOMPLETE (not run) — the audit was not consolidated\n\n${why}\n\nThe synthesis step did not return a report, so what follows is the raw per-dimension output. Nothing here is an approval: read each dimension's own verdict below; the audit's own verdict is the recorded one at the very end.\n\n${blob}`
  const synthPrompt = `You are consolidating a Rust audit. Below are the per-dimension results. Produce ONE markdown report — do not invent findings, only merge what is given:

1. An **overall verdict** line — the worst case across dimensions. If any dimension's verdict LEADS with \`INCOMPLETE\` — it never executed or its tooling was absent (\`INCOMPLETE (not run)\`), or it claimed a green while showing no work (\`INCOMPLETE (no evidence …)\`) — the overall verdict line MUST contain the string \`INCOMPLETE\`.
2. A **dimension → verdict** table, one row per dimension. A dimension listed under COULD NOT RUN below gets the verdict \`INCOMPLETE (not run)\` — written exactly that way, with a note naming what was missing. A dimension listed under NO EVIDENCE below gets \`INCOMPLETE (no evidence)\` — it claimed a green but showed no \`Evidence:\` line, so its verdict is not trusted (the tool may have run, so do NOT call it tooling-absent). NEVER render either as Approve or as a blank or green cell: a reader must be able to tell "ran, found nothing" from "never ran" from "claimed clean but showed nothing", and these exact strings are the ones that are machine-read. A dimension listed under RUBRIC NOT READ below keeps the verdict it reported, with a note that its rubric was not read, so that part of it was not checked.
3. **Findings by severity** (Critical first), each tagged with its dimension and location + a one-line fix direction.
4. A short **"Fix first"** list of the highest-leverage items.

NOT RUN (the agent failed, was skipped or reported an unread rubric; use INCOMPLETE (not run) even if its raw output claims a pass): ${notRun.length ? notRun.join(', ') : 'none'}
COULD NOT RUN (reported back, but its tooling was absent so nothing was checked; treat as uncovered, never a pass): ${couldNotRun.length ? couldNotRun.join(', ') : 'none'}
NO EVIDENCE (claimed a green but showed no work, so the verdict is not trusted — the tool may have run; treat as uncovered, never a pass, but do NOT assert its tooling was absent): ${noEvidence.length ? noEvidence.join(', ') : 'none'}
RUBRIC NOT READ (reported a Block without reading its rubric: the Block stands, the rubric's part was not checked): ${rubricNotRead.length ? rubricNotRead.join(', ') : 'none'}

RESULTS:
${blob}${VERDICT_RULE}`

  // Held to the same standard as every dimension: the synth prompt ends with the same VERDICT_RULE,
  // so text without that line is not a consolidation — it is a refusal or a preamble, and treating
  // it as the report filed an Approve for a run nobody consolidated.
  // There was a guard here that tried to tell a consolidation from a republication of its input.
  // It is gone, and that is the honest disposition rather than a regression: every version of it —
  // a 200-character prefix probe, a line-overlap fraction, a count of section headings — rejected
  // real consolidations, and a false not-run here throws the whole audit away and hands the reader
  // the raw blob under an INCOMPLETE banner, which is the expensive error everywhere on this
  // branch. What it bought was near nothing: the record's roll-up is worst-wins over dimensions and
  // already carries `synthesized`, so an echo cannot produce a false approval in the store, and the
  // text a reader sees on a caught echo embeds the same blob the echo would have shown. Five rounds
  // of refinement on a guard whose threshold no falsifier could reach is its own verdict.
  // The catch is belt-and-braces and unreachable today: `tryOne` already catches everything
  // `runAgent` can throw, and `notRunNote` cannot throw. Kept so a future throw kills one step
  // rather than the whole audit; no falsifier reaches it, and it is not claimed as covered.
  const synthesis = await runAnswering(ctx, '', synthPrompt, hasVerdictLine, undefined, 'VERDICT: line').catch((e: unknown) => ({
    ok: false,
    text: '',
    note: `The synthesis call itself threw: ${e instanceof Error ? e.message : String(e)}`,
  }))
  // WHY it died, in the reader's hands. A refusal, a twenty-minute timeout and an errored session are
  // three different things to do next, and they used to print the same sentence.
  const report = synthesis.ok ? synthesis.text : unsynthesized(synthesis.note)
  // The record is told the synthesis died, rather than left to infer it from text: the fallback
  // report embeds the dimension blob, so reading a verdict out of it picks up the LAST dimension's
  // line and files an Approve for a run that was never consolidated.
  // The reader is handed what the record says: a report the record does not agree with ends with the record's verdict
  // and what it did not cover, a model's passing consolidation of an incomplete or blocked audit included.
  const record = buildAuditRecord({ results, baseRef, hasUnsafe, synthesisText: report, synthesized: synthesis.ok })
  await writeRecord(ctx, record)
  return reportOfRecord(report, record)
}
