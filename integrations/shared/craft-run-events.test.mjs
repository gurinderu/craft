// The progress a host's tool shows of a binary's run: a task the pace asked again for the provider's request rate is
// retried, not failed (cli/crates/craft-agent/src/runner.rs says it so).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { ASKED_AGAIN, START, advance, progressLine } from './craft-run-events.mjs'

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
