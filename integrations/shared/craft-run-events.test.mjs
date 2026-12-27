// The progress a host's tool shows of a binary's run: a task the pace asked again for the provider's request rate is
// retried, not failed (cli/crates/craft-agent/src/runner.rs says it so).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { ASKED_AGAIN, START, WAITING_PHASE, advance, begun, progressLine } from './craft-run-events.mjs'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')

/** The progress line after each of `events`, from the start. @param {import('./craft-run-events.mjs').ReviewEvent[]} events */
function lines(events) {
  let p = START
  return events.map(e => progressLine((p = advance(p, e))))
}

test('a task asked again for the request rate is counted retried, never failed, and its next run counted as any', () => {
  const said = lines([
    { type: 'round', round: 1, phase: 'lenses', tasks: 1 },
    { type: 'task_started', id: 'a' },
    { type: 'task_failed', id: 'a', reason: `${ASKED_AGAIN}: ERROR: 429 Too Many Requests` },
    { type: 'task_started', id: 'a' },
    { type: 'task_finished', id: 'a' },
  ])
  assert.deepEqual(said, [
    'craft review: lenses, round 1 — 0 running, 0 done',
    'craft review: lenses, round 1 — 1 running, 0 done',
    'craft review: lenses, round 1 — 0 running, 0 done, 1 retried',
    'craft review: lenses, round 1 — 1 running, 0 done, 1 retried',
    'craft review: lenses, round 1 — 0 running, 1 done, 1 retried',
  ])
})

test('the run directory is kept once the binary names it, the line unchanged', () => {
  const p = advance(START, { type: 'run_identified', run: '/r/run-1', repo: null })
  assert.equal(p.run, '/r/run-1')
  assert.equal(advance(p, { type: 'round', round: 1, phase: 'lenses', tasks: 1 }).run, '/r/run-1')
  assert.equal(progressLine(p), progressLine(START))
})

test('a run has begun once the binary went past the phases it can refuse in, or named its directory', () => {
  const after = (/** @type {import('./craft-run-events.mjs').ReviewEvent[]} */ ...events) => begun(events.reduce(advance, START))
  assert.equal(after(), false)
  assert.equal(after({ type: 'log', line: 'craft plugin root: /p' }, { type: 'phase', name: 'start' }), false)
  assert.equal(after({ type: 'phase', name: 'resume' }), false)
  assert.equal(after({ type: 'phase', name: 'start' }, { type: 'phase', name: 'prepare' }), true)
  assert.equal(after({ type: 'phase', name: 'resume' }, { type: 'phase', name: WAITING_PHASE }), true)
  assert.equal(after({ type: 'phase', name: 'start' }, { type: 'run_identified', run: '/r', repo: null }), true)
})

test('any other failure is counted failed', () => {
  const said = lines([
    { type: 'task_started', id: 'a' },
    { type: 'task_failed', id: 'a', reason: 'codex exited 1: boom' },
  ])
  assert.equal(said.at(-1), 'craft review: starting — 0 running, 0 done, 1 failed')
})

test('the re-ask is read in the words the binary says it in', () => {
  const runner = fs.readFileSync(path.join(root, 'cli/crates/craft-agent/src/runner.rs'), 'utf8')
  assert.ok(runner.includes(`format!("${ASKED_AGAIN}: {}", r.said)`), ASKED_AGAIN)
})

test("while the review waits on the change's mutants, the progress says so and for how long, and stops saying it after", () => {
  const waiting = "waiting on the change's mutants: up to 266s more, until they end or their budget of 600s, counted from their launch, is spent"
  const said = lines([
    { type: 'round', round: 2, phase: 'lenses', tasks: 1 },
    { type: 'log', line: 'round 2 (lenses): 1 task(s) — lens' },
    { type: 'task_started', id: 'a' },
    { type: 'task_finished', id: 'a' },
    { type: 'phase', name: WAITING_PHASE },
    { type: 'log', line: waiting },
    { type: 'round', round: 3, phase: 'verify', tasks: 1 },
  ])
  assert.deepEqual(said.slice(3), [
    'craft review: lenses, round 2 — 0 running, 1 done',
    'craft review: mutants, round 2 — 0 running, 1 done',
    `craft review: mutants, round 2 — ${waiting}`,
    'craft review: verify, round 3 — 0 running, 1 done',
  ])
})

test('the waiting phase is the one the binary names', () => {
  const drive = fs.readFileSync(path.join(root, 'cli/bin/craft/src/run/drive.rs'), 'utf8')
  assert.ok(drive.includes(`name: "${WAITING_PHASE}".into()`), WAITING_PHASE)
})
