// A tool on the binary refuses a host without craft's read-only agent before integrations/shared/ is loaded: a plugin
// copy without it (or a checkout whose modules fail to load) still says why nothing ran.
import { test, vi } from 'vitest'
import assert from 'node:assert/strict'
import os from 'node:os'
import { runOnBinary } from './binary-run.ts'

vi.mock('../../shared/craft-run.mjs', () => {
  throw new Error('integrations/shared/ is not here')
})

test('the agents are checked before integrations/shared/ is loaded, and before the tool reads its arguments', async () => {
  /** @type {import('./host.ts').Host} */
  const host = {
    directory: os.tmpdir(),
    worktree: os.tmpdir(),
    sh: () => Promise.resolve(''),
    callerModel: () => Promise.resolve(undefined),
    agents: () => Promise.resolve(['build']),
    runChild: () => Promise.reject(new Error('no child may run')),
  }
  const answer = await runOnBinary(host, 'audit', {}, () => Promise.reject(new Error('the arguments were read')))
  assert.equal(answer.title, 'craft audit: INCOMPLETE')
  assert.match(answer.output, /no `review-task` agent.*Nothing ran\.$/)
})
