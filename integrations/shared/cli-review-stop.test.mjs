import assert from 'node:assert/strict'
import fs from 'node:fs'
import { test } from 'vitest'

import { limitStop, recoveryFailure, seenOf, stopRead } from './cli-review-stop.mjs'

const parity = JSON.parse(fs.readFileSync(new URL('../../content/parity/stop-causes.json', import.meta.url), 'utf8'))

test('every cause the driver stops for is one the binary files a line for (content/parity/stop-causes.json)', () => {
  for (const cause of ['start', 'limit', 'rate', 'harness', 'step', 'rounds']) assert.ok(cause in parity.causes, cause)
})

test('what the driver saw of a lost step is said, never its cause, which the binary chooses (cli/bin/craft/src/unfinished/cause.rs)', () => {
  assert.deepEqual(seenOf({ error: 'refused', harness: '' }, 'weekly'), { harness: true, limit: 'weekly' })
  assert.deepEqual(seenOf({ error: 'the command printed no JSON' }, ''), { harness: false, limit: '' })
  assert.deepEqual(seenOf({ error: 'stopped: usage limit reached (weekly (soon))' }, ''), { harness: false, limit: 'weekly (soon)' }, 'the read stopped on it')
  assert.equal(limitStop({ error: "stopped: usage limit reached (You've hit your limit)" }), true)
  assert.equal(limitStop({ error: 'stopped: usage limit reached', harness: '' }), false)
  assert.equal(limitStop({ error: 'the command printed no JSON' }), false)
})

test('a known limit replaces a lost answer, but not an explicit harness refusal', () => {
  const lost = { error: 'the command printed no JSON' }
  const refused = { error: 'permission denied', harness: '/bin/craft review submit' }
  assert.deepEqual(stopRead(lost, 'weekly limit'), { error: 'stopped: usage limit reached (weekly limit)' })
  assert.deepEqual(stopRead(lost, ''), lost)
  assert.deepEqual(stopRead(refused, 'weekly limit'), refused)
})

test('recovery distinguishes a failed command from a lost answer, including an unquoted harness refusal', () => {
  const command = "/b/craft review status --run '/r' --brief"
  for (const code of [1, 2, 124, 137]) {
    const got = { exitCode: code, stdout: '', stderr: 'cannot read state' }
    assert.deepEqual(recoveryFailure(got, command), { error: `\`${command}\`: the command exited ${String(code)}: cannot read state` })
  }
  assert.deepEqual(recoveryFailure({ exitCode: 1, stdout: '', stderr: 'Permission for this action was denied. The command was not run.' }, command), {
    error: "the harness's permission check refused the command, not craft: it quoted none",
    harness: '',
  })
  for (const got of [null, {}, { limit: 'weekly limit' }, { cut: 'page unreadable' }, { exitCode: 0, stdout: 'cut JSON', stderr: '' }])
    assert.equal(recoveryFailure(got, command), null)
})
