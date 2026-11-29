// A tool on the binary refuses a host without craft's read-only agent before integrations/shared/ is loaded: a plugin
// copy without it (or a checkout whose modules fail to load) still says why nothing ran — through the tools' own
// entries, the review's reading of its flags included.
import { test, vi } from 'vitest'
import assert from 'node:assert/strict'
import os from 'node:os'
import { TOOLS } from './tools.ts'

vi.mock('../../shared/craft-run.mjs', () => {
  throw new Error('integrations/shared/ is not here')
})

/** @type {import('./host.ts').Host} */
const host = {
  directory: os.tmpdir(),
  worktree: os.tmpdir(),
  sh: () => Promise.resolve(''),
  callerModel: () => Promise.resolve(undefined),
  agents: () => Promise.resolve(['build']),
  runChild: () => Promise.reject(new Error('no child may run')),
}

test('each tool on the binary checks the agents before integrations/shared/ is loaded or its arguments read', async () => {
  for (const [name, args] of /** @type {const} */ ([
    ['review', { args: '--base main --prior-decisions /tmp/records.json' }],
    ['audit', { path: 'src "a b"' }],
    ['triage-findings', { report: '/tmp/f.md' }],
  ])) {
    const spec = TOOLS.find(t => t.name === name)
    assert.ok(spec, name)
    const answer = await spec.run(host, args, {})
    assert.ok(typeof answer === 'object', name)
    assert.match(answer.title, /^craft (review|audit|triage): INCOMPLETE$/, name)
    assert.match(answer.output, /no `review-task` agent.*Nothing ran\.$/, name)
  }
})
