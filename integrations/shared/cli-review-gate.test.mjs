// review's gate alone (gateOnly, integrations/shared/cli-review-gate.mjs): the command it has the service agent run, the answer it
// builds from the binary's JSON — a red gate in the review's own words — and what may stand beside it.
import { readFileSync } from 'node:fs'
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { binaryRefusal, engineArgsOf, filedUnfinished, runEngine } from './engine-harness.mjs'
import { gateAnswer } from './cli-review-gate.mjs'
import { finishedAnswer } from './cli-review-verdict.mjs'
import { finishedStep } from './cli-review-step.mjs'

// The provenance the CLI writes for a flakeless Nix gate whose linters both ran clean, kept by its parity test
// (cli/crates/craft-review/src/gate/nix_broken_tests.rs): the reason below is read off it, so the two cannot drift.
const LINTED = JSON.parse(readFileSync(new URL('../../content/parity/gate-provenance.json', import.meta.url), 'utf8')).nixFlakelessLinted
const RED = '⛔ Block — mechanical gate is red (rust). Fix the gate before a semantic review is worthwhile.'
const SECTION = '## Gate\n\n- **rust**: FAIL — clippy (Cargo.toml): fail\n  - Failed: clippy (Cargo.toml): mismatched types at src/lib.rs:1\n\n'
/** The binary's printed gate. @param {Record<string, unknown>} over */
const printed = over => ({
  exitCode: 0,
  stderr: '',
  stdout: JSON.stringify({
    base: 'main',
    head: 'abcdef1234567890',
    outcome: 'fail',
    line: RED,
    section: SECTION,
    gate: { tracks: [{ profile: 'rust', status: 'fail' }] },
    ...over,
  }),
})

test("a red gate answers with the review's own line, then the gate's section", () => {
  const got = gateAnswer(printed({}))
  assert.ok('answer' in got)
  assert.equal(
    got.answer,
    `## Verdict\n\n${RED}\n\nThe mechanical gate alone over main..abcdef123456: no lens ran and no run record was filed.\n\n${SECTION.trim()}`,
  )
})

test('green, not established and nothing to gate each say so; an unusable output is an error', () => {
  /** @param {Record<string, unknown>} over */
  const line = over => {
    const g = gateAnswer(printed(over))
    return 'answer' in g ? (g.answer.split('\n')[2] ?? '') : g.error
  }
  assert.equal(line({ outcome: 'pass', line: '' }), '✅ Approve — mechanical gate is green (rust).')
  assert.match(line({ outcome: 'unknown', line: '' }), /^⚠️ Warning — the gate was not established locally \(rust\): its signal is unknown/)
  const why = 'the gate was not established locally (rust: unknown); CI for abc1234: clippy green (checks clippy) — informs only, not a pass'
  assert.equal(line({ outcome: 'unknown', line: why }), `⚠️ Warning — ${why}: its signal is unknown, neither a failure nor a pass; the Gate section says why.`)
  const none = gateAnswer(printed({ outcome: 'none', line: '', section: '', gate: {} }))
  assert.ok('answer' in none)
  assert.match(none.answer, /^## Verdict\n\n✅ Approve — no Rust or Nix file in the change/)
  assert.match(none.answer, /## Gate\n\nNothing to gate/)
  const nothing = {
    outcome: 'none',
    line: '',
    gate: {
      tracks: [
        { profile: 'nix', status: 'nothing', provenance: LINTED },
        { profile: 'rust', status: 'nothing' },
      ],
    },
  }
  assert.equal(
    line(nothing),
    '✅ Approve — the mechanical gate had nothing to establish (nix: no flake.nix, and statix and deadnix ran; rust: no Cargo package holds the changed .rs files).',
  )
  const unlinted = { outcome: 'none', line: '', gate: { tracks: [{ profile: 'nix', status: 'nothing', provenance: 'nix flake check: no flake.nix' }] } }
  assert.equal(line(unlinted), '✅ Approve — the mechanical gate had nothing to establish (nix: no flake.nix, and no .nix file left to lint).')
  assert.deepEqual(gateAnswer({ exitCode: 0, stdout: 'nope', stderr: '' }), { error: 'the gate printed no JSON: nope' })
  assert.deepEqual(gateAnswer(printed({ outcome: 'maybe' })), { error: 'the gate printed no outcome' })
  assert.match(
    /** @type {{ error: string }} */ (gateAnswer({ exitCode: 2, stdout: '', stderr: 'unrecognized subcommand' })).error,
    /exited 2: unrecognized subcommand/,
  )
})

test('the engine runs the gate alone: one service step, `craft review gate`, no run, no record', async () => {
  const run = await runEngine('review', {
    args: { gateOnly: true, base: 'main', craftBin: '/opt/craft', _via: 'parent-engine' },
    script: { 'step:gate': printed({}) },
  })
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:gate'],
    'no start, no record agent',
  )
  assert.match(
    run.calls[0]?.prompt ?? '',
    /^Run exactly this one command, in one Bash call with a timeout of 420000 ms \(it builds and lints the branch for the mechanical gate\), the line between the heredoc's markers copied character for character:\n\n\/opt\/craft review gate --engine-args - <<'CRAFT_ENGINE_ARGS'$/m,
  )
  assert.deepEqual(
    engineArgsOf(run, 'step:gate'),
    { gateOnly: true, base: 'main', craftBin: '/opt/craft', _via: 'parent-engine' },
    'the binary reads the repository and base from them',
  )
  assert.match(run.report, new RegExp(`^## Verdict\\n\\n${RED.replace(/[().]/g, '\\$&')}`))
  const dead = await runEngine('review', { args: { gateOnly: true, craftBin: '/opt/craft' }, script: { 'step:gate': null } })
  assert.match(dead.report, /^## Verdict\n\n⚠️ INCOMPLETE — review's gate did not run: the service agent returned no command output/)
})

test('the gate alone the binary refused answers in its words and files the refusal through it, apart from any run', async () => {
  const why = 'review cannot honour `path` beside gateOnly=true: the gate alone reads only the change against its base and runs no review. Nothing ran.'
  const cls = 'an argument value review cannot use was refused, nothing ran'
  const run = await runEngine('review', {
    args: { gateOnly: true, craftBin: '/opt/craft', path: 'crates/a', repo: '/w' },
    script: { 'step:gate': binaryRefusal([[why, cls]]), 'step:unfinished': { exitCode: 0, stdout: '{"filed":true,"lost":[]}', stderr: '' } },
  })
  assert.equal(run.report.split('\n')[2], `⚠️ INCOMPLETE — ${why}`)
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:gate', 'step:unfinished'],
  )
  const filed = filedUnfinished(run)
  assert.deepEqual([filed?.['refused'], filed?.['cwd'], filed?.['run']], [cls, '/w', undefined])
})

test('a finished answer lists its degraded notes', () => {
  const note =
    'round 1: 2 task(s) on `craft:rust-reviewer` ran on the default agent type instead, without its rubric (the first threw: boom) — this run is weaker than a normal one, not broken.'
  const odd = 'round 2: something else'
  const answer = finishedAnswer({
    run: '/r',
    report: '/r/report.md',
    verdict: 'Warning',
    line: 'Warning — 1 Medium',
    degraded: true,
    degradedNotes: [note, odd],
    findings: [{ severity: 'Medium', file: 'src/a.rs', line: 4, title: 't', ruleId: '', tier: 'confirmed' }],
  })
  assert.ok(answer.includes(`Degraded section says how.\n- ${note}\n- ${odd}\n\n`))
})

test("a finished step's memory part rides in the answer verbatim, before the findings list", () => {
  const sections =
    '\n\n## Rejected before (set aside — not in the verdict)\n- Medium · `src/a.rs:3` · t · w · REJECTED BEFORE: r — a\n\n## Memory\n- memory: none — x\n'
  const read = finishedStep({ run: '/r', done: true, report: '/r/report.md', verdict: 'Approve', memorySections: sections })
  assert.ok('step' in read)
  assert.equal(read.step.memorySections, sections)
  const answer = finishedAnswer(read.step)
  assert.ok(answer.includes(`(run /r).\n\n${sections.trim()}\n\n## Findings\n`), answer)
  assert.ok(!finishedAnswer({ ...read.step, memorySections: '' }).includes('## Memory'))
})

test("a finished step's worktree line — craft's own worktree of the PR given — rides in the answer", () => {
  const line =
    "pr=7: this checkout's HEAD `a` does not hold PR #7's head `b`, so craft reviewed it in its own detached worktree /h/.craft/worktrees/r/pr-7 (laid now)"
  const read = finishedStep({ run: '/r', done: true, report: '/r/report.md', verdict: 'Approve', worktree: line })
  assert.ok('step' in read)
  assert.equal(read.step.worktree, line)
  assert.ok(finishedAnswer(read.step).includes(`${line}.`), finishedAnswer(read.step))
  assert.ok(!finishedAnswer({ ...read.step, worktree: '' }).includes('worktree'))
})
