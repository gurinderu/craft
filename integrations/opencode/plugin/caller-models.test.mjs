// Tiered `--models` derivation from the calling session's model (caller-models.ts): avoids collapsing sonnet/haiku
// tiers onto an opus caller and strips inflated high-thinking variants while never inventing unlisted model IDs.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { stripInflatedVariant, tierSpec } from './caller-models.ts'

/** @param {string} providerID @param {string[]} ids */
const models = (providerID, ids) => ids.map(modelID => ({ providerID, modelID }))

test('stripInflatedVariant strips #high, #xhigh and #max (case-insensitively) and keeps other variants', () => {
  for (const variant of ['high', 'HIGH', 'xhigh', 'max', 'Max']) {
    assert.deepEqual(stripInflatedVariant({ providerID: 'meridian', modelID: 'claude-opus-5-5', variant }), {
      providerID: 'meridian',
      modelID: 'claude-opus-5-5',
    })
  }
  for (const variant of ['medium', 'low', 'default', 'fast']) {
    assert.deepEqual(stripInflatedVariant({ providerID: 'p', modelID: 'm', variant }), {
      providerID: 'p',
      modelID: 'm',
      variant,
    })
  }
  assert.deepEqual(stripInflatedVariant({ providerID: 'p', modelID: 'm' }), { providerID: 'p', modelID: 'm' })
})

test('a Claude Opus #high caller expands to verified sibling tiers on the same provider without #high', () => {
  const available = [
    ...models('meridian', [
      'claude-haiku-4-5',
      'claude-haiku-5-5',
      'claude-opus-4-6',
      'claude-opus-4-7',
      'claude-opus-5-5',
      'claude-sonnet-4-6',
      'claude-sonnet-5',
      'claude-sonnet-5-5',
    ]),
    ...models('other', ['claude-sonnet-9-9', 'claude-haiku-9-9']),
  ]
  assert.equal(
    tierSpec({ providerID: 'meridian', modelID: 'claude-opus-5-5', variant: 'high' }, available),
    'opus=meridian/claude-opus-5-5,sonnet=meridian/claude-sonnet-5-5,haiku=meridian/claude-haiku-5-5',
  )
  // When exact version siblings (4-7) do not exist, picks the highest verified sibling <= caller version on that provider.
  assert.equal(
    tierSpec({ providerID: 'meridian', modelID: 'claude-opus-4-7', variant: 'xhigh' }, available),
    'opus=meridian/claude-opus-4-7,sonnet=meridian/claude-sonnet-4-6,haiku=meridian/claude-haiku-4-5',
  )
})

test('a Claude Opus caller with only sonnet available falls haiku back to sonnet, and with only haiku keeps sonnet on opus', () => {
  assert.equal(
    tierSpec({ providerID: 'anthropic', modelID: 'claude-opus-4-6', variant: 'max' }, models('anthropic', ['claude-opus-4-6', 'claude-sonnet-4-6'])),
    'opus=anthropic/claude-opus-4-6,sonnet=anthropic/claude-sonnet-4-6,haiku=anthropic/claude-sonnet-4-6',
  )
  assert.equal(
    tierSpec({ providerID: 'anthropic', modelID: 'claude-opus-4-6' }, models('anthropic', ['claude-opus-4-6', 'claude-haiku-4-5'])),
    'opus=anthropic/claude-opus-4-6,sonnet=anthropic/claude-opus-4-6,haiku=anthropic/claude-haiku-4-5',
  )
})

test('a Claude Sonnet caller never upgrades opus above sonnet, and downgrades haiku when verified', () => {
  const available = models('meridian', ['claude-opus-5-5', 'claude-sonnet-5-5', 'claude-haiku-5-5'])
  assert.equal(
    tierSpec({ providerID: 'meridian', modelID: 'claude-sonnet-5-5', variant: 'high' }, available),
    'opus=meridian/claude-sonnet-5-5,sonnet=meridian/claude-sonnet-5-5,haiku=meridian/claude-haiku-5-5',
  )
  // Haiku caller stays on haiku without inventing or upgrading anything.
  assert.equal(tierSpec({ providerID: 'meridian', modelID: 'claude-haiku-5-5', variant: 'high' }, available), 'meridian/claude-haiku-5-5')
})

test('bare tier IDs (claude-agent) and slash-prefixed IDs (openrouter) match only within the same prefix', () => {
  assert.equal(
    tierSpec({ providerID: 'claude-agent', modelID: 'opus', variant: 'high' }, models('claude-agent', ['opus', 'sonnet', 'haiku'])),
    'opus=claude-agent/opus,sonnet=claude-agent/sonnet,haiku=claude-agent/haiku',
  )
  const openrouter = models('openrouter', ['anthropic/claude-opus-4.6', 'anthropic/claude-sonnet-4.6', 'anthropic/claude-haiku-4.5', 'other/claude-sonnet-9.9'])
  assert.equal(
    tierSpec({ providerID: 'openrouter', modelID: 'anthropic/claude-opus-4.6', variant: 'high' }, openrouter),
    'opus=openrouter/anthropic/claude-opus-4.6,sonnet=openrouter/anthropic/claude-sonnet-4.6,haiku=openrouter/anthropic/claude-haiku-4.5',
  )
})

test('dated Anthropic IDs compare major/minor versions cleanly and skip bracketed model IDs the CLI rejects', () => {
  const available = models('anthropic', ['claude-opus-4-5-20250901', 'claude-sonnet-4-5-20250929', 'claude-haiku-4-5-20251001', 'claude-sonnet-4-5[1m]'])
  assert.equal(
    tierSpec({ providerID: 'anthropic', modelID: 'claude-opus-4-5-20250901' }, available),
    'opus=anthropic/claude-opus-4-5-20250901,sonnet=anthropic/claude-sonnet-4-5-20250929,haiku=anthropic/claude-haiku-4-5-20251001',
  )
  // A bracketed sibling is skipped because craft's OpenCode model regex rejects `[1m]`.
  assert.equal(
    tierSpec({ providerID: 'anthropic', modelID: 'claude-opus-4-5' }, models('anthropic', ['claude-opus-4-5', 'claude-sonnet-4-5[1m]'])),
    'anthropic/claude-opus-4-5',
  )
})

test('non-Claude callers and callers with no listed siblings fall back safely without inventing model names', () => {
  const claudePool = models('openai', ['claude-sonnet-5-5', 'claude-haiku-5-5'])
  assert.equal(tierSpec({ providerID: 'openai', modelID: 'gpt-6', variant: 'high' }, claudePool), 'openai/gpt-6')
  assert.equal(tierSpec({ providerID: 'openai', modelID: 'gpt-6', variant: 'medium' }, claudePool), 'openai/gpt-6#medium')
  // No available models listed: never invents sibling IDs that could fail preflight.
  assert.equal(tierSpec({ providerID: 'meridian', modelID: 'claude-opus-5-5', variant: 'high' }, []), 'meridian/claude-opus-5-5')
  // Only other providers list siblings: never crosses provider boundaries.
  assert.equal(
    tierSpec({ providerID: 'meridian', modelID: 'claude-opus-5-5', variant: 'high' }, models('anthropic', ['claude-sonnet-5-5', 'claude-haiku-5-5'])),
    'meridian/claude-opus-5-5',
  )
})
