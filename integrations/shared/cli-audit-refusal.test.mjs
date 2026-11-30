// The audit engine's refusals (integrations/shared/cli-audit-options.mjs, integrations/shared/cli-step-driver.mjs): an
// argument it cannot hand on is refused before any agent, and filed by no one — the binary that files records was
// never got —; one the binary refuses at the start is said in the binary's words and filed by the binary as a refusal
// (realm @nick/craft, nodes #588, #551).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { filedUnfinished, runEngine } from './engine-harness.mjs'
import { FILED, RESOLVED, labels, ran } from './audit-engine-script.mjs'

test('an argument the binary refuses at the start is filed as a refusal, in the binary’s words', async () => {
  const run = await runEngine('audit', {
    args: { path: 'nowhere' },
    script: { 'step:resolve': RESOLVED, 'step:start': ran('', 2, 'craft: the path "nowhere" holds no tracked file'), 'step:unfinished': FILED },
  })
  assert.match(run.report, /INCOMPLETE — audit: the path "nowhere" holds no tracked file\. Nothing ran\./)
  const filed = filedUnfinished(run)
  assert.equal(filed?.['refused'], 'an argument value audit cannot use was refused, nothing ran')
  assert.equal(filed['run'], undefined, 'a start the binary refused opened no run')
  assert.doesNotMatch(run.report, /No run record was filed/)
})

for (const [name, args] of Object.entries({
  'an argument the engine does not take': { base: 'main' },
  'a budget of zero': { batchBytes: 0 },
  'a budget that is no whole number': { lensAgents: '1.5' },
  'a path holding a control character': { path: 'src\nrm' },
  'an empty path': { path: '' },
  'a blank path in a list': { path: ['src', ' '] },
  'a relative repo': { repo: 'rel' },
  'run= beside a start option': { run: '/r/run', path: 'src' },
}))
  test(`${name} is refused before any agent, and says no record was filed`, async () => {
    const run = await runEngine('audit', { args, script: {} })
    assert.deepEqual(labels(run), [])
    assert.match(run.report, /^## Verdict\n⚠️ INCOMPLETE — /)
    assert.match(run.report, /No run record was filed: the argument was refused before the craft binary was got\./)
  })
