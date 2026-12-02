// The submit and status commands every kind of run spells (integrations/shared/cli-step-commands.mjs), the kind's word in
// each.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { stepCommands } from './cli-step-commands.mjs'
import { submitCommand } from './cli-review-commands.mjs'

test("each command names the run kind's subcommand", () => {
  const triage = stepCommands('triage')
  assert.equal(triage.status('craft', '/r'), "craft triage status --run '/r'")
  assert.equal(triage.briefStatus('craft', '/r'), "craft triage status --run '/r' --brief")
  assert.equal(triage.submit('craft', '/r', {}), "craft triage submit --run '/r'")
})

test('only the audit names the plugin root on its submit', () => {
  const said = { resume: true, craftRoot: '/p/craft' }
  assert.equal(stepCommands('audit').submit('craft', '/r', said), "craft audit submit --run '/r' --resume --craft-root '/p/craft'")
  assert.equal(stepCommands('audit').submit('craft', '/r', { craftRoot: '' }), "craft audit submit --run '/r'")
  assert.equal(stepCommands('triage').submit('craft', '/r', said), "craft triage submit --run '/r' --resume")
})

test('a submit says only what differs from the binary default', () => {
  assert.equal(
    submitCommand('craft', '/r', { observed: '{"round":1,"tasks":[]}', limit: 'cap', resume: true, recordRoot: '/p' }, { agents: 3, tokens: 9 }),
    `craft review submit --run '/r' --observed '{"round":1,"tasks":[]}' --limit 'cap' --resume --record-root '/p' --agents 3 --output-tokens 9 --output-tokens-scope turn-delta --paged`,
  )
})

test("a note hands the binary the round's observations, quoted for the shell", () => {
  assert.equal(stepCommands('audit').note('craft', '/r', `{"said":"it's"}`), `craft audit note --run '/r' --observed '{"said":"it'\\''s"}'`)
})
