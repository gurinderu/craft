// The engine's arguments as a driver hands them to the binary (integrations/shared/cli-step-args.mjs): what it reads of
// them before the binary answers, the heredoc that carries them whole, and the binary's refusal read back.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { argsIssued, argumentRefused, givenOf, withArgs } from './cli-step-args.mjs'

/** The class the binary prints for arguments that did not reach it whole (cli/crates/craft-step/src/claude/args.rs). */
const UNREAD = "the engine's arguments did not reach the binary whole, nothing ran"

test('the driver reads only absolute paths an agent can quote; the rest stays in the arguments for the binary to judge', () => {
  const a = { craftBin: '/b/my craft', craftRoot: 'rel', repo: '/w', run: 'C:\\r\\run', depth: 'deep' }
  assert.deepEqual(givenOf(a), { json: JSON.stringify(a), repo: '/w', craftBin: "'/b/my craft'", craftRoot: '', run: 'C:\\r\\run' })
  assert.deepEqual(givenOf({ craftBin: 'craft', repo: '/w\n', run: 7 }), {
    json: '{"craftBin":"craft","repo":"/w\\n","run":7}',
    repo: '',
    craftBin: null,
    craftRoot: '',
    run: '',
  })
})

test('the arguments reach the command whole through a quoted heredoc, whatever they hold', () => {
  const json = JSON.stringify({ title: "it's $(exit 9) `x` \\ CRAFT_ENGINE_ARGS", body: 'two\nlines' })
  const out = spawnSync('bash', ['-c', withArgs('cat', json).replace('cat --engine-args -', 'cat')], { encoding: 'utf8' })
  assert.equal(out.stdout, `${json}\n`)
  assert.equal(argsIssued('/b/craft triage start'), "/b/craft triage start --engine-args - <<'CRAFT_ENGINE_ARGS'")
})

test("the binary's refusal: only what it printed, with each class; nothing else is one", () => {
  const printed = {
    exitCode: 2,
    stdout: JSON.stringify({
      refused: [
        { why: 'a. Nothing ran.', class: 'c1' },
        { why: 'b', class: 'c2' },
      ],
    }),
    stderr: 'craft: a b',
  }
  assert.deepEqual(argumentRefused(printed), [
    ['a. Nothing ran.', 'c1'],
    ['b', 'c2'],
  ])
  const said = { exitCode: 2, stdout: '{"refused":[{"why":1}]}', stderr: 'craft: the path "x" holds no tracked file\n' }
  assert.equal(argumentRefused(said), null, 'a refusal is only what the binary printed as one')
  const clap = { exitCode: 2, stdout: '', stderr: "error: unexpected argument '--engine-args' found\n\nUsage: craft triage start [OPTIONS]" }
  assert.equal(argumentRefused(clap), null, 'a command line clap refused is a lost step, not the caller’s argument')
  assert.equal(argumentRefused({ exitCode: 2, stdout: '', stderr: '' }), null, 'nothing said is no refusal')
  assert.equal(argumentRefused({ ...printed, exitCode: 1 }), null)
  assert.equal(argumentRefused(null), null)
  const harness = { exitCode: 2, stdout: '', stderr: 'Permission for this action was denied. The command was not run.' }
  assert.equal(argumentRefused(harness), null, "the harness's refusal is no argument refused")
})

test("arguments that did not reach the binary whole are no refused argument: the hand-off is the driver's, the step is lost", () => {
  const unread = {
    exitCode: 2,
    stdout: JSON.stringify({ refused: [{ why: 'the engine’s arguments did not reach the binary as one JSON object', class: UNREAD }] }),
    stderr: 'craft: the engine’s arguments did not reach the binary as one JSON object',
  }
  assert.equal(argumentRefused(unread), null)
})
