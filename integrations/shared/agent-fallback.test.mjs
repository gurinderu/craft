// Direct tests of integrations/shared/agent-fallback.mjs: which errors are about an unregistered agent type.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { isAgentTypeMissing } from './agent-fallback.mjs'

// The harness's own words for an unregistered agent type, observed 2026-10-06 by calling the Agent tool
// with `subagent_type: craft:rust-reviewer` in a session where craft was not enabled (realm @nick/craft #152).
const OBSERVED = "Agent type 'craft:rust-reviewer' not found. Available agents: claude, claude-code-guide, Explore, general-purpose, Plan, statusline-setup"

test('the observed harness error for an unregistered agent type is recognised as one', () => {
  assert.equal(isAgentTypeMissing(OBSERVED, 'craft:rust-reviewer'), true)
  assert.equal(isAgentTypeMissing(OBSERVED), true, 'by its wording alone, without the agent name')
})

test('only an error about the agent type counts: a missing model or a 404 does not', () => {
  assert.equal(isAgentTypeMissing("agent type 'craft:x' not found", 'craft:x'), true)
  assert.equal(isAgentTypeMissing('craft:x not found', 'craft:x'), true)
  assert.equal(isAgentTypeMissing('model claude-x not found', 'craft:x'), false)
  assert.equal(isAgentTypeMissing('404 Not Found', 'craft:x'), false)
})
