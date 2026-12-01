import { test } from 'vitest'
import assert from 'node:assert/strict'
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, utimesSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { readFileSync as readFile } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { dirname, join as joinPath } from 'node:path'
import {
  parseVerdict,
  buildAuditRecord,
  indexProjection,
  writeRecord,
  hasEvidence,
  EVIDENCE_MARKER,
  EVIDENCE_LINE,
  auditDimensions,
  auditSynthesisInput,
  reportOfRecord,
} from './run-record.mjs'

test('parseVerdict picks the worst signal in the text', () => {
  assert.equal(parseVerdict('all good, Approve'), 'Approve')
  assert.equal(parseVerdict('some Warning here'), 'Warning')
  assert.equal(parseVerdict('Concerns about layering'), 'Warning')
  assert.equal(parseVerdict('⛔ Block — must fix'), 'Block')
  assert.equal(parseVerdict('At-risk structure'), 'Block')
  assert.equal(parseVerdict('Miri: UB-found'), 'Block')
  assert.equal(parseVerdict(''), 'Approve')
  // Word boundaries: prose containing "block" must NOT register as Block.
  assert.equal(parseVerdict('no blocking issues found'), 'Approve')
  assert.equal(parseVerdict('unblocked the pipeline'), 'Approve')
})

test('parseVerdict never turns a dimension that could not run into an Approve', () => {
  assert.equal(parseVerdict('INCOMPLETE (not run) — cargo-semver-checks is absent'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('verdict: incomplete (not run)'), 'INCOMPLETE (not run)')
  // A real signal still outranks it: partial coverage with findings is not merely "uncovered".
  assert.equal(parseVerdict('Block — UB-found, and the rest is INCOMPLETE'), 'Block')
  assert.equal(parseVerdict('Warning, plus one INCOMPLETE dimension'), 'Warning')
})

test('parseVerdict does not read the bare word "incomplete" in prose as a verdict', () => {
  // This runs over an agent's whole free-text report, where "incomplete" is ordinary English.
  // A false INCOMPLETE on a run that was fine is what trains readers to ignore the marker.
  assert.equal(parseVerdict('Approve — coverage of untested paths is incomplete, but nothing found'), 'Approve')
  assert.equal(parseVerdict('the docs are incomplete'), 'Approve')
  assert.equal(parseVerdict('INCOMPLETE coverage of the feature powerset'), 'Approve')
  // The verdict phrase itself still registers, whitespace-tolerantly.
  assert.equal(parseVerdict('## Verdict\nINCOMPLETE  ( not run ) — nothing was scanned'), 'INCOMPLETE (not run)')
})

test('parseVerdict keeps an unanticipated INCOMPLETE wording out of the green bucket', () => {
  // Six rust-audit dimensions have no agent file — only a prompt string — so the exact phrase is not
  // guaranteed. Anything SHOUTED and used as a verdict must land non-permissively, never on Approve.
  assert.equal(parseVerdict('INCOMPLETE — cargo-hack is not installed'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE (not-run)'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('Verdict: INCOMPLETE, nothing was measured'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('## Verdict\nINCOMPLETE\n\nNo coverage tool is present.'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('| deps | INCOMPLETE |'), 'INCOMPLETE (not run)')
  // ...and the prose sense still does not, in either direction.
  assert.equal(parseVerdict('Approve. INCOMPLETE coverage of the powerset, but every build passed.'), 'Approve')
  assert.equal(parseVerdict('Approve — the docs are incomplete.'), 'Approve')
})

test('parseVerdict reads the prescribed wording with its punctuation dropped', () => {
  // A model told to end with `INCOMPLETE (not run)` that writes `INCOMPLETE not run` has done what
  // it was asked, near enough. Under a bare "not followed by a letter" shape test that is
  // space-then-letter and falls through to Approve — a dimension that ran nothing recorded as a
  // clean pass, the exact failure-reads-as-success direction this whole parser exists to close.
  assert.equal(parseVerdict('INCOMPLETE not run'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE Not run'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE run: no toolchain'), 'INCOMPLETE (not run)')
  // The rest of the closed continuation set: the words a REASON opens with.
  assert.equal(parseVerdict('INCOMPLETE no toolchain available'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE nothing was scanned'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE never ran — no cargo-mutants'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE because cargo-hack is missing'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE since the toolchain is absent'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE due to a missing toolchain'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE cannot run miri here'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE unable to run miri'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE missing cargo-semver-checks'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE absent toolchain'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE unavailable in this environment'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE skipped: no unsafe blocks'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE skip — nothing to measure'), 'INCOMPLETE (not run)')
  // Admitting those continuations must NOT reopen the adjective use.
  assert.equal(parseVerdict('Approve — INCOMPLETE coverage of the feature powerset'), 'Approve')
  assert.equal(parseVerdict('the docs are incomplete'), 'Approve')
  assert.equal(parseVerdict('Approve. Test coverage is incomplete but adequate.'), 'Approve')
  assert.equal(parseVerdict('Approve — INCOMPLETE documentation of the public API'), 'Approve')
})

test('parseVerdict reads the structured VERDICT: line, last one wins', () => {
  assert.equal(parseVerdict('Nothing found.\n\nVERDICT: APPROVE'), 'Approve')
  assert.equal(parseVerdict('Some notes.\n\nVERDICT: WARNING'), 'Warning')
  assert.equal(parseVerdict('UB everywhere.\n\nVERDICT: BLOCK'), 'Block')
  assert.equal(parseVerdict('cargo-hack absent.\n\nVERDICT: INCOMPLETE'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('**VERDICT: BLOCK**'), 'Block')
  assert.equal(parseVerdict('verdict: block'), 'Block')
  // The last one is the agent's own; an earlier one is a quoted example.
  assert.equal(parseVerdict('Example: `VERDICT: INCOMPLETE` if tooling is absent.\n\nVERDICT: APPROVE'), 'Approve')
  // Structured beats free-text keywords anywhere above it.
  assert.equal(parseVerdict('At-risk in places, blocking nothing.\n\nVERDICT: WARNING'), 'Warning')
})

test('parseVerdict does not fire on an agent quoting its own instruction (failure A)', () => {
  // Every dimension prompt plants the literal `INCOMPLETE (not run)` in the model's context. An
  // unanchored whole-text match turned a clean run that MENTIONED the instruction into a not-run.
  assert.equal(
    parseVerdict(
      'I was instructed to report INCOMPLETE (not run) if the toolchain is absent.\n' + 'cargo-audit was present and ran cleanly.\n\nVerdict: Approve',
    ),
    'Approve',
  )
  assert.equal(parseVerdict('I was instructed to report INCOMPLETE (not run) if absent. It ran cleanly.\n\nVERDICT: APPROVE'), 'Approve')
})

test('parseVerdict does not read an emphasised prose adjective as a verdict (failure B)', () => {
  assert.equal(parseVerdict('The doc coverage here is INCOMPLETE.\n\nVerdict: Approve'), 'Approve')
  assert.equal(parseVerdict('Test coverage is **INCOMPLETE** in two modules...\n\nVerdict: Approve'), 'Approve')
  // A stated verdict outranks a table cell mentioning the token for one dimension.
  assert.equal(parseVerdict('| doc coverage | INCOMPLETE |\n\nVerdict: Approve'), 'Approve')
})

test('parseVerdict keeps unanticipated INCOMPLETE wordings out of Approve (failure C)', () => {
  assert.equal(parseVerdict('INCOMPLETE could not run'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE verdict (no toolchain)'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE status — sandbox has no network'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE result: cargo-deny is not installed'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE analysis: tool missing'), 'INCOMPLETE (not run)')
  assert.equal(parseVerdict('INCOMPLETE report: cargo not present'), 'INCOMPLETE (not run)')
})

test('buildAuditRecord rolls the top-level verdict up worst-wins over the dimensions', () => {
  // The synthesis text alone is not trusted: a real dimension table nearly always contains the word
  // "Warning" somewhere, which is what made the top-level INCOMPLETE marker unreachable.
  const rec = buildAuditRecord({
    results: [
      { label: 'security', ok: true, text: 'VERDICT: APPROVE' },
      { label: 'semver', ok: true, text: 'cargo-semver-checks absent.\n\nVERDICT: INCOMPLETE' },
    ],
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'All good.\n\nVERDICT: APPROVE',
  })
  assert.equal(rec.verdict, 'INCOMPLETE (not run)')
  assert.deepEqual(rec.incomplete, ['semver'])
  assert.deepEqual(rec.notRun, [])
  // A worse dimension still wins, and the incomplete one stays visible despite the collapse.
  const rec2 = buildAuditRecord({
    results: [
      { label: 'review', ok: true, text: 'VERDICT: BLOCK' },
      { label: 'deps', ok: true, text: 'VERDICT: INCOMPLETE' },
    ],
    baseRef: '',
    hasUnsafe: false,
    synthesisText: 'VERDICT: WARNING',
  })
  assert.equal(rec2.verdict, 'Block (INCOMPLETE)')
  assert.deepEqual(rec2.incomplete, ['deps'])
})

test('buildAuditRecord suffixes the verdict so partial coverage survives worst-wins', () => {
  // worstOf ranks INCOMPLETE below Warning, so a partial run collapsed to the bare token "Warning"
  // and `craft runs retro` — which counts partial coverage with /INCOMPLETE/i over the verdict
  // string — scored it as fully covered. The suffix is the shape that file already understands.
  const warned = buildAuditRecord({
    results: [
      { label: 'review', ok: true, text: 'VERDICT: WARNING' },
      { label: 'deps', ok: true, text: 'VERDICT: INCOMPLETE' },
    ],
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'VERDICT: WARNING',
  })
  assert.equal(warned.verdict, 'Warning (INCOMPLETE)')
  assert.deepEqual(warned.incomplete, ['deps'])
  // A dimension whose session never returned is partial coverage too, even though `incomplete` —
  // which is about dimensions that RAN — cannot carry it.
  const crashed = buildAuditRecord({
    results: [
      { label: 'review', ok: true, text: 'VERDICT: WARNING' },
      { label: 'miri', ok: false, text: '' },
    ],
    baseRef: 'main',
    hasUnsafe: true,
    synthesisText: 'VERDICT: WARNING',
  })
  assert.equal(crashed.verdict, 'Warning (INCOMPLETE)')
  assert.deepEqual(crashed.incomplete, [])
  assert.deepEqual(crashed.notRun, ['miri'])
  // Full coverage is never suffixed, and an all-incomplete roll-up keeps its own single token
  // rather than growing a second one.
  const clean = buildAuditRecord({
    // A trusted green now carries an `Evidence:` line (invariant #53, ported): without it the gate
    // would demote this to INCOMPLETE, which is a different test. Here we want a real clean dimension.
    results: [{ label: 'review', ok: true, text: 'Evidence: ran cargo clippy/test.\n\nVERDICT: APPROVE' }],
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'VERDICT: APPROVE',
  })
  assert.equal(clean.verdict, 'Approve')
  const nothing = buildAuditRecord({
    results: [{ label: 'deps', ok: true, text: 'VERDICT: INCOMPLETE' }],
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'VERDICT: APPROVE',
  })
  assert.equal(nothing.verdict, 'INCOMPLETE (not run)')
})

test('the structured VERDICT line is authoritative only in the mandated uppercase', () => {
  // Case-insensitivity made an ordinary prose closing line structural, so it outranked the evidence
  // it contradicts — the exact inversion the fallback below was built to prevent.
  assert.equal(parseVerdict('Critical: UB. Block.\n\nVerdict: Approve'), 'Block')
  assert.equal(parseVerdict('Critical: UB. Block.\n\nverdict: approve'), 'Block')
  assert.equal(parseVerdict('Concerns noted.\n\nVerdict: Approve'), 'Warning')
  // With nothing to contradict it, a prose line still reads as Approve — via the fallback.
  assert.equal(parseVerdict('Nothing found.\n\nVerdict: Approve'), 'Approve')
  // The mandated form stays authoritative and still outranks contradicting evidence.
  assert.equal(parseVerdict('## Verdict\nBlock — bad\n\nVERDICT: APPROVE'), 'Approve')
  assert.equal(parseVerdict('looks fine\n\nVERDICT: BLOCK'), 'Block')
  // A mixed-case token is not the mandated form: it falls through to be weighed, not obeyed.
  assert.equal(parseVerdict('Critical: UB. Block.\n\nVERDICT: Approve'), 'Block')
})

test('buildAuditRecord assembles dimensions, notRun, and a null findings field', () => {
  const rec = buildAuditRecord({
    results: [
      { label: 'security', ok: true, text: 'Approve — clean\nEvidence: ran cargo-audit and cargo-deny.' },
      { label: 'architecture', ok: false, text: '' },
    ],
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'overall verdict: Warning',
  })
  assert.equal(rec.schemaVersion, 1)
  assert.equal(rec.runtime, 'opencode')
  assert.equal(rec.kind, 'workflow')
  assert.equal(rec.name, 'rust-audit')
  // Warning from synthesisText, suffixed because `architecture` never ran.
  assert.equal(rec.verdict, 'Warning (INCOMPLETE)')
  assert.equal(rec.findings, null)
  assert.equal(rec.nested, false)
  assert.equal(rec.via, null)
  assert.deepEqual(rec.scout, { baseRef: 'main', hasUnsafe: false })
  assert.deepEqual(rec.dimensions, [
    { dimension: 'security', ran: true, verdict: 'Approve' },
    { dimension: 'architecture', ran: false, verdict: '' },
  ])
  assert.deepEqual(rec.notRun, ['architecture'])
})

// ---- the evidence gate (invariant #53), ported from the Claude Code engine ----

test('hasEvidence reads the marker with content after it, and rejects the empty readings', () => {
  assert.equal(hasEvidence('Evidence: ran cargo-audit over 214 crates'), true)
  assert.equal(hasEvidence('all clean\nEvidence: read src/db.rs'), true)
  assert.equal(hasEvidence('Evidence:'), false)
  assert.equal(hasEvidence('Evidence:   '), false)
  assert.equal(hasEvidence('ran the tools, all green'), false)
  assert.equal(hasEvidence(''), false)
  assert.equal(hasEvidence(null), false)
})

test('the runtime marker is the one the opencode rubrics emit', () => {
  // Pin the marker this engine READS to the marker the rubrics WRITE, so the two halves cannot drift
  // — the opencode-side counterpart of integrations/shared/audit-evidence.test.mjs's EVIDENCE.field[0] tripwire.
  const here = dirname(fileURLToPath(import.meta.url))
  const rubric = readFile(joinPath(here, '..', 'agents', 'rust-reviewer.md'), 'utf8')
  assert.ok(rubric.includes(EVIDENCE_MARKER), 'rust-reviewer.md must carry the marker the gate reads')
})

test('hasEvidence rejects a marker buried in a line of prose (line-anchored, not a substring)', () => {
  // The gate scanned the WHOLE report with indexOf, so a finding that quotes the marker in prose
  // ("no `Evidence:` of bounds") satisfied it — a no-work green waved through, the costly false-green
  // in an engine running inside someone else's repo. It must read a LINE that BEGINS with the marker.
  // RED before the line-anchoring fix.
  assert.equal(hasEvidence('cargo-audit found no `Evidence:` of bounds checking'), false)
  assert.equal(hasEvidence('a finding: the log has no Evidence: field populated'), false)
  // ...and a real line beginning with the marker still counts, decoration-free and after whitespace.
  assert.equal(hasEvidence('all clean\nEvidence: ran cargo-audit over 214 crates'), true)
  assert.equal(hasEvidence('  Evidence: ran the tools'), true)
})

test('hasEvidence tolerates ordinary markdown decoration on the Evidence line (line-anchored, not strict)', () => {
  // MAYATNIK correction (node #38): the strict line-anchored scan rejected the markdown emphasis a model
  // routinely puts on a labelled line — `**Evidence:**`, `- Evidence:`, `> Evidence:`, `` `Evidence:` `` —
  // demoting an honest green to INCOMPLETE. On the opencode engine hasEvidence reads the agent's FULL
  // markdown report, where emphasis is the norm, so it was the more exposed of the two copies. The fix
  // reuses the SAME cosmetic class the VERDICT scanner already strips (`[ \t>*_`#-]`), testing the marker
  // at the first NON-decoration column. RED before the change. Held identical to the lib copy.
  assert.equal(hasEvidence('**Evidence:** ran cargo test'), true)
  assert.equal(hasEvidence('- Evidence: ran cargo-audit'), true)
  assert.equal(hasEvidence('* Evidence: ran cargo-audit'), true)
  assert.equal(hasEvidence('> Evidence: read src/db.rs'), true)
  assert.equal(hasEvidence('`Evidence:` ran the tool'), true)
  assert.equal(hasEvidence('# Evidence: ran cargo-audit'), true)
  // A decorated marker with no real content after it is still empty (the gate is not weakened).
  assert.equal(hasEvidence('**Evidence:**'), false)
  assert.equal(hasEvidence('- Evidence:   '), false)
  // The buried-marker protection stands: a marker after real prose is still rejected.
  assert.equal(hasEvidence('*note* Evidence: buried after a word'), false)
})

test('hasEvidence tolerates case and a stray space before the colon (held identical to the lib copy)', () => {
  // The mirror of the decoration tolerance on the axis models also vary: case and a stray space before
  // the colon are the same marker. The fix lands on both engine copies together. RED before the change.
  assert.equal(hasEvidence('EVIDENCE: ran cargo test'), true)
  assert.equal(hasEvidence('evidence: ran cargo test'), true)
  assert.equal(hasEvidence('Evidence : ran cargo test'), true)
  assert.equal(hasEvidence('**EVIDENCE:** ran cargo test'), true) // case AND decoration together
  // Not weakened on the other axis: buried and decorated-but-empty stay false, in any case.
  assert.equal(hasEvidence('the EVIDENCE: is buried after a word'), false)
  assert.equal(hasEvidence('**EVIDENCE:**'), false)
})

test('the reader regex accepts the canonical writer marker (held identical to the lib stitch)', () => {
  // hasEvidence anchors with EVIDENCE_LINE, not a direct EVIDENCE_MARKER reference, so this pins the
  // reader to the canon: reword the marker without teaching the regex and it fails first.
  assert.ok(EVIDENCE_LINE.test(EVIDENCE_MARKER), 'the canonical marker must match the reader regex')
})

test('a green whose only "Evidence:" is buried in a finding is demoted, not trusted', () => {
  // The finding-3 exploit end to end: a dimension self-reports APPROVE, does no work, but its prose
  // happens to contain the marker. Before the line-anchoring fix buildAuditRecord trusted it.
  const rec = buildAuditRecord({
    results: [{ label: 'security', ok: true, text: 'Reviewed for the `Evidence:` marker pattern; none found.\n\nVERDICT: APPROVE' }],
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'Consolidated.\n\nVERDICT: APPROVE',
  })
  assert.match(rec.verdict, /INCOMPLETE/, 'a buried marker no longer waves the green through')
  assert.deepEqual(rec.noEvidence, ['security'])
})

test('the opencode tool-dimension marker (EVIDENCE_RULE) is built from the gate constant, not a hardcoded copy', () => {
  // The six tool dimensions get their evidence requirement from EVIDENCE_RULE in rust-audit.ts; the
  // gate reads EVIDENCE_MARKER here. Nothing pinned the two, so a reworded EVIDENCE_RULE marker would
  // demote every honest tool-dimension green with the suite green. EVIDENCE_RULE must DERIVE its
  // marker from EVIDENCE_MARKER. RED before rust-audit.ts imports and interpolates it.
  const here = dirname(fileURLToPath(import.meta.url))
  const src = readFile(joinPath(here, 'rust-audit.ts'), 'utf8')
  assert.match(
    src,
    /import\s*\{[^}]*\bEVIDENCE_MARKER\b[^}]*\}\s*from\s*["']\.\/run-record\.mjs["']/,
    'rust-audit.ts must import EVIDENCE_MARKER from run-record.mjs',
  )
  const decl = src.slice(src.indexOf('const EVIDENCE_RULE'))
  assert.ok(decl.startsWith('const EVIDENCE_RULE'), 'EVIDENCE_RULE is declared')
  assert.match(decl.slice(0, 500), /EVIDENCE_MARKER/, 'EVIDENCE_RULE must build its marker from EVIDENCE_MARKER, not a hardcoded string')
})

test('buildAuditRecord demotes a self-reported green with no Evidence line to INCOMPLETE', () => {
  // The headline of the port: on opencode a dimension that self-reported APPROVE with nothing shown
  // was trusted exactly as before, so invariant #53 was unenforced here. It must now demote.
  const rec = buildAuditRecord({
    results: [{ label: 'security', ok: true, text: 'All clean.\n\nVERDICT: APPROVE' }],
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'Consolidated.\n\nVERDICT: APPROVE',
  })
  assert.match(rec.verdict, /INCOMPLETE/, 'a claimed green with nothing shown is not trusted')
  assert.deepEqual(rec.noEvidence, ['security'], 'it lands in the noEvidence bucket')
  assert.deepEqual(rec.incomplete, [], 'and NOT in incomplete — the tool may have run, this is not tooling-absent')
  const security = rec.dimensions.find(d => d.dimension === 'security')
  assert.ok(security)
  assert.match(security.verdict, /^INCOMPLETE \(no evidence/, 'the demoted dimension keeps the honest verdict')
})

test('a green WITH an Evidence line survives the gate', () => {
  const rec = buildAuditRecord({
    results: [{ label: 'security', ok: true, text: 'cargo-audit clean.\nEvidence: ran cargo-audit over 214 crates.\n\nVERDICT: APPROVE' }],
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'Evidence: merged.\n\nVERDICT: APPROVE',
  })
  assert.equal(rec.verdict, 'Approve', 'shown work keeps the green')
  assert.deepEqual(rec.noEvidence, [])
  assert.deepEqual(rec.incomplete, [])
})

test('the gate reads the NORMALISED verdict — an off-vocabulary green with no evidence still demotes', () => {
  // parseVerdict maps Healthy/Clean and their kin onto Approve before the gate sees them, so a
  // dimension that ended `VERDICT: APPROVE` after a Healthy body with no Evidence line is demoted.
  const rec = buildAuditRecord({
    results: [{ label: 'architecture', ok: true, text: 'Healthy layering.\n\nVERDICT: APPROVE' }],
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'Evidence: merged.\n\nVERDICT: APPROVE',
  })
  assert.match(rec.verdict, /INCOMPLETE/)
  assert.deepEqual(rec.noEvidence, ['architecture'])
})

// ---- auditSynthesisInput: the report the human reads is gated from the SAME source as the record ----

test('auditSynthesisInput demotes a green-no-evidence dimension in the report input, matching the record', () => {
  // Finding 2: on opencode the demotion lived only in buildAuditRecord (the STORE); the synthesis blob
  // was built from the RAW text still carrying `VERDICT: APPROVE`, so the returned report a human reads
  // could show the dimension green while the store said INCOMPLETE. The report input must now demote it.
  const results = [{ label: 'security', ok: true, text: 'All clean.\n\nVERDICT: APPROVE' }]
  const { blob, noEvidence, couldNotRun, notRun } = auditSynthesisInput(results)
  assert.deepEqual(noEvidence, ['security'], 'the no-evidence bucket the synth prompt renders')
  assert.deepEqual(couldNotRun, [])
  assert.deepEqual(notRun, [])
  // The blob header carries the GATED verdict, not a bare "ran" or the raw Approve — so the synthesised
  // report (and the raw-blob fallback when synthesis dies) shows the dimension demoted.
  assert.match(blob, /^### security \(INCOMPLETE \(no evidence — claimed Approve\)\)/)
  assert.doesNotMatch(blob.split('\n')[0] ?? '', /\(ran\)/)
  // Report and record cannot disagree: both derive from auditDimensions / the same evidence gate.
  const rec = buildAuditRecord({ results, baseRef: 'main', hasUnsafe: false, synthesisText: 'x\n\nVERDICT: APPROVE' })
  assert.deepEqual(rec.noEvidence, noEvidence, 'the store and the report input name the same demoted dimension')
})

test('auditSynthesisInput keeps a green WITH an Evidence line green, and the header shows the verdict', () => {
  const results = [{ label: 'security', ok: true, text: 'clean.\nEvidence: ran cargo-audit.\n\nVERDICT: APPROVE' }]
  const { blob, noEvidence } = auditSynthesisInput(results)
  assert.deepEqual(noEvidence, [])
  assert.match(blob, /^### security \(Approve\)/)
})

test('auditSynthesisInput marks a died dimension not-run and separates it from a no-evidence demotion', () => {
  const results = [
    { label: 'security', ok: false, text: '' },
    { label: 'deps', ok: true, text: 'Duplicate versions found.\n\nVERDICT: WARNING' },
    { label: 'semver', ok: true, text: 'All good.\n\nVERDICT: APPROVE' },
  ]
  const { blob, notRun, couldNotRun, noEvidence } = auditSynthesisInput(results)
  assert.deepEqual(notRun, ['security'])
  assert.deepEqual(couldNotRun, [])
  assert.deepEqual(noEvidence, ['semver'], 'the un-evidenced green is demoted; the Warning is untouched')
  assert.match(blob, /### security \(INCOMPLETE \(not run\)\)/)
  assert.match(blob, /### deps \(Warning\)/)
  assert.match(blob, /### semver \(INCOMPLETE \(no evidence/)
})

test('auditDimensions is the shared computation buildAuditRecord reads', () => {
  const results = [
    { label: 'security', ok: true, text: 'clean.\nEvidence: ran cargo-audit.\n\nVERDICT: APPROVE' },
    { label: 'deps', ok: true, text: 'nothing shown.\n\nVERDICT: APPROVE' },
  ]
  const dims = auditDimensions(results)
  const rec = buildAuditRecord({ results, baseRef: 'main', hasUnsafe: false, synthesisText: 'Evidence: merged.\n\nVERDICT: APPROVE' })
  assert.deepEqual(rec.dimensions, dims, 'the record projects auditDimensions verbatim')
})

test('indexProjection carries runtime and nulls findingsTotal when findings is null', () => {
  const rec = {
    schemaVersion: 1,
    runtime: 'opencode',
    ts: 'T',
    kind: 'workflow',
    name: 'rust-audit',
    project: '/p',
    commit: 'abc',
    dirty: true,
    verdict: 'Approve',
    findings: null,
    nested: false,
    via: null,
    dimensions: [{ dimension: 'x' }],
  }
  assert.deepEqual(indexProjection(rec), {
    schemaVersion: 1,
    runtime: 'opencode',
    ts: 'T',
    kind: 'workflow',
    name: 'rust-audit',
    project: '/p',
    commit: 'abc',
    dirty: true,
    verdict: 'Approve',
    findingsTotal: null,
    nested: false,
    via: null,
  })
})

test('writeRecord writes a detail file and appends one index line', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'craft-obs-'))
  process.env['CRAFT_RUNS_DIR'] = dir
  // A fake workspace: its probe runner answers the git probes with canned output.
  /** @type {import('./run-record.mjs').ShellCtx} */
  const ctx = {
    worktree: '/proj',
    directory: '/proj',
    sh: cmd => Promise.resolve(cmd.includes('rev-parse') ? 'abc1234' : ''), // status --porcelain → clean
  }
  try {
    await writeRecord(
      ctx,
      buildAuditRecord({
        results: [{ label: 'security', ok: true, text: 'Approve' }],
        baseRef: 'main',
        hasUnsafe: false,
        synthesisText: 'Approve',
      }),
    )
    const lines = readFileSync(join(dir, 'index.jsonl'), 'utf8').trim().split('\n')
    assert.equal(lines.length, 1)
    const line = JSON.parse(lines[0] ?? '')
    assert.equal(line.runtime, 'opencode')
    assert.equal(line.kind, 'workflow')
    assert.equal(line.name, 'rust-audit')
    assert.equal(line.project, '/proj')
    assert.equal(line.commit, 'abc1234')
    assert.equal(line.dirty, false)
    assert.equal(line.findingsTotal, null)
    assert.match(line.ts, /^\d{4}-\d{2}-\d{2}T\d{2}-\d{2}-\d{2}Z$/)
    const detail = readdirSync(dir).filter(f => f.endsWith('.json'))
    assert.equal(detail.length, 1)
  } finally {
    delete process.env['CRAFT_RUNS_DIR']
  }
})

test("writeRecord appends under the store's index lock: it takes over a dead writer's stale lock", async () => {
  const dir = mkdtempSync(join(tmpdir(), 'craft-obs-'))
  process.env['CRAFT_RUNS_DIR'] = dir
  const lock = join(dir, 'index.jsonl.lock')
  writeFileSync(lock, 'dead\n')
  const old = new Date(Date.now() - 60_000)
  utimesSync(lock, old, old)
  /** @type {import('./run-record.mjs').ShellCtx} */
  const ctx = { worktree: '/proj', directory: '/proj', sh: () => Promise.resolve('') }
  try {
    await writeRecord(ctx, buildAuditRecord({ results: [], baseRef: 'main', hasUnsafe: false, synthesisText: 'Approve' }))
    assert.equal(readFileSync(join(dir, 'index.jsonl'), 'utf8').trim().split('\n').length, 1)
    assert.equal(existsSync(lock), false, 'the stale lock was taken over and released: the append went through the lock')
  } finally {
    delete process.env['CRAFT_RUNS_DIR']
    rmSync(dir, { recursive: true, force: true })
  }
})

test('a run that was never consolidated is not filed as Approve', () => {
  // The text fix was real but text-only: the fallback report EMBEDS the dimension blob, so
  // parseVerdict picked up the last dimension's VERDICT line and filed an Approve for a run nobody
  // consolidated. The human saw INCOMPLETE and index.jsonl saw Approve for the same run — worse
  // than either alone, since only the store is machine-read afterwards.
  const results = [
    { label: 'review', ok: true, text: 'nothing found\nEvidence: ran cargo clippy/test; read the changed files.\n\nVERDICT: APPROVE' },
    { label: 'tests-cov', ok: true, text: 'coverage fine\nEvidence: ran cargo llvm-cov and cargo test --doc.\n\nVERDICT: APPROVE' },
  ]
  const fallback = '## ⚠️ INCOMPLETE (not run) — the audit was not consolidated\n\n' + results.map(r => `### ${r.label}\n\n${r.text}`).join('\n\n')

  const died = buildAuditRecord({ results, baseRef: 'main', hasUnsafe: false, synthesisText: fallback, synthesized: false })
  assert.match(died.verdict, /INCOMPLETE/, 'a run that was not consolidated cannot be an Approve')

  // And the ordinary path is unaffected: a real synthesis still decides with the dimensions.
  const lived = buildAuditRecord({
    results,
    baseRef: 'main',
    hasUnsafe: false,
    synthesisText: 'all clear\n\nVERDICT: APPROVE',
    synthesized: true,
  })
  assert.equal(lived.verdict, 'Approve')
})

test('the default keeps every existing caller honest', () => {
  // `synthesized` defaults to true, so a caller that does not pass it behaves exactly as before —
  // the flag adds a way to say "this never ran", it does not quietly change what the others mean.
  const results = [{ label: 'review', ok: true, text: 'VERDICT: WARNING' }]
  const r = buildAuditRecord({ results, baseRef: '', hasUnsafe: false, synthesisText: 'VERDICT: WARNING' })
  assert.equal(r.verdict, 'Warning')
})

test('an unconsolidated audit is partial in the record, at every severity', async () => {
  // Not only when every dimension approved. `worstOf` lifts the all-Approve case to INCOMPLETE by
  // accident, so the two tests covering this passed whether or not the property held — an
  // unconsolidated Warning run was byte-identical to a consolidated one, and the reader was shown
  // the "not consolidated" banner while the store said Warning.
  const { buildAuditRecord } = await import('./run-record.mjs')
  for (const token of ['WARNING', 'BLOCK']) {
    const r = buildAuditRecord({
      results: [
        { label: 'a', ok: true, text: `VERDICT: ${token}` },
        { label: 'b', ok: true, text: `VERDICT: ${token}` },
      ],
      synthesisText: 'raw blob',
      synthesized: false,
    })
    assert.match(r.verdict, /INCOMPLETE/, `an unconsolidated ${token} run is partial`)
  }
  const whole = buildAuditRecord({
    results: [{ label: 'a', ok: true, text: 'VERDICT: WARNING' }],
    synthesisText: 'consolidated\n\nVERDICT: WARNING',
    synthesized: true,
  })
  assert.equal(whole.verdict, 'Warning', 'and a consolidated one is not')
})

test('reportOfRecord returns an agreeing report as it came and ends any other with the recorded verdict (issue 580)', () => {
  const ran = { label: 'review', ok: true, text: 'Evidence: ran cargo clippy.\nVERDICT: WARNING' }
  const agreed = buildAuditRecord({ results: [ran], synthesisText: 'merged\n\nVERDICT: WARNING' })
  assert.equal(reportOfRecord('merged\n\nVERDICT: WARNING', agreed), 'merged\n\nVERDICT: WARNING')
  // Every dimension covered, but the consolidation milder than a dimension: the record's Warning is the last word.
  const milder = reportOfRecord('merged\n\nVERDICT: APPROVE', buildAuditRecord({ results: [ran], synthesisText: 'merged\n\nVERDICT: APPROVE' }))
  assert.equal(parseVerdict(milder), 'Warning')
  assert.match(milder, /^Every dimension ran and showed its work\.$/m)
  // Not consolidated: a Warning stays the Warning, and the reader is told what the record says is missing.
  const raw = 'raw blob\n\nVERDICT: APPROVE'
  const died = buildAuditRecord({ results: [ran], synthesisText: raw, synthesized: false })
  const shown = reportOfRecord(raw, died)
  assert.ok(shown.startsWith(raw))
  assert.match(shown, /^## Recorded verdict: Warning \(INCOMPLETE\)$/m)
  assert.match(shown, /^- Not consolidated: /m)
  assert.ok(shown.endsWith('\nVERDICT: WARNING'))
  // A partial audit no dimension found fault with reads INCOMPLETE, never APPROVE.
  const lost = buildAuditRecord({ results: [{ label: 'deps', ok: false, text: '' }], synthesisText: 'VERDICT: APPROVE' })
  assert.ok(reportOfRecord('VERDICT: APPROVE', lost).endsWith('\n- Not run: deps\n\nVERDICT: INCOMPLETE'))
  // The same verdict is not agreement when the report does not say what the record did not cover.
  assert.ok(reportOfRecord('VERDICT: INCOMPLETE', lost).endsWith('\n- Not run: deps\n\nVERDICT: INCOMPLETE'))
})
