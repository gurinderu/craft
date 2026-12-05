// The audit engine's refusals (integrations/shared/cli-step-driver.mjs): the engine's arguments go to the binary whole,
// which judges them (cli/crates/craft-step/src/claude/args/audit.rs; realm @nick/craft, node #562), and every refusal
// it prints is the answer in its words, filed by the binary as a refusal apart from any run (realm @nick/craft, nodes
// #588, #551).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { binaryRefusal, engineArgsOf, filedUnfinished, runEngine } from './engine-harness.mjs'
import { FILED, RESOLVED } from './audit-engine-script.mjs'

test('an argument the binary refuses at the start is filed as a refusal, in the binary’s words', async () => {
  const run = await runEngine('audit', {
    args: { path: 'nowhere' },
    script: {
      'step:resolve': RESOLVED,
      // As the binary prints a value only its run judges to a driver (cli/bin/craft/src/engine_args.rs, `judged`).
      'step:start': binaryRefusal([
        ['audit: the path "nowhere" holds no tracked file. Nothing ran.', 'an argument value audit cannot use was refused, nothing ran'],
      ]),
      'step:unfinished': FILED,
    },
  })
  assert.match(run.report, /INCOMPLETE — audit: the path "nowhere" holds no tracked file\. Nothing ran\./)
  const filed = filedUnfinished(run)
  assert.equal(filed?.['refused'], 'an argument value audit cannot use was refused, nothing ran')
  assert.equal(filed['run'], undefined, 'a start the binary refused opened no run')
  assert.doesNotMatch(run.report, /No run record was filed/)
})

test("every refusal the binary printed of the engine's arguments is said at once, the first one's class filed", async () => {
  const args = { run: '/r/run', path: 'src', batchBytes: 'x' }
  const beside =
    'audit cannot honour `path`, `batchBytes` beside run=: a resumed run keeps its start options. Drop them to resume it, or start a new run to change them. Nothing ran.'
  const budget = 'batchBytes="x" refused: not a positive whole number. Nothing ran.'
  const run = await runEngine('audit', {
    args,
    script: {
      'step:resolve': RESOLVED,
      'step:resume': binaryRefusal([
        [beside, 'start options beside run= were refused, nothing ran'],
        [budget, 'a budget argument refused — not a positive whole number, nothing ran'],
      ]),
      'step:unfinished': FILED,
    },
  })
  assert.deepEqual(engineArgsOf(run, 'step:resume'), args)
  assert.equal(run.report.split('\n\n')[0], `## Verdict\n⚠️ INCOMPLETE — ${beside} ${budget}`)
  const filed = filedUnfinished(run)
  assert.deepEqual([filed?.['refused'], filed?.['run']], ['start options beside run= were refused, nothing ran', undefined], 'never into the run it named')
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:resolve', 'step:resume', 'step:unfinished'],
    'no recovery of a run the binary refused to resume',
  )
})
