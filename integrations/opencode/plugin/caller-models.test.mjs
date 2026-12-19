// Tiered `--models` derivation from the calling session's model (caller-models.ts): avoids collapsing sonnet/haiku
// tiers onto an opus caller and strips inflated high-thinking variants while never inventing unlisted model IDs.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { performance } from 'node:perf_hooks'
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

test('canonical unsuffixed IDs always beat :thinking, -thinking, :free, :beta; dated snapshots break ties by newer 8-digit date', () => {
  const suffixedFirst = models('openrouter', [
    'anthropic/claude-opus-4.7',
    'anthropic/claude-sonnet-4.6:thinking',
    'anthropic/claude-sonnet-4.6:free',
    'anthropic/claude-sonnet-4.6:beta',
    'anthropic/claude-sonnet-4.6',
    'anthropic/claude-haiku-4.5-thinking',
    'anthropic/claude-haiku-4.5',
  ])
  assert.equal(
    tierSpec({ providerID: 'openrouter', modelID: 'anthropic/claude-opus-4.7' }, suffixedFirst),
    'opus=openrouter/anthropic/claude-opus-4.7,sonnet=openrouter/anthropic/claude-sonnet-4.6,haiku=openrouter/anthropic/claude-haiku-4.5',
  )
  assert.equal(
    tierSpec({ providerID: 'openrouter', modelID: 'anthropic/claude-opus-4.7' }, [...suffixedFirst].reverse()),
    'opus=openrouter/anthropic/claude-opus-4.7,sonnet=openrouter/anthropic/claude-sonnet-4.6,haiku=openrouter/anthropic/claude-haiku-4.5',
  )
  // Dash-suffixed -thinking never beats canonical claude-sonnet-4-5.
  assert.equal(
    tierSpec(
      { providerID: 'anthropic', modelID: 'claude-opus-4-6' },
      models('anthropic', ['claude-opus-4-6', 'claude-sonnet-4-5', 'claude-sonnet-4-5-thinking']),
    ),
    'opus=anthropic/claude-opus-4-6,sonnet=anthropic/claude-sonnet-4-5,haiku=anthropic/claude-sonnet-4-5',
  )
  // Dated snapshots break ties by newer 8-digit date, and canonical dated still beats :thinking.
  const dated = models('anthropic', ['claude-opus-4-6', 'claude-sonnet-4-5-20250514', 'claude-sonnet-4-5-20251001', 'claude-sonnet-4-5-20251001:thinking'])
  assert.equal(
    tierSpec({ providerID: 'anthropic', modelID: 'claude-opus-4-6' }, dated),
    'opus=anthropic/claude-opus-4-6,sonnet=anthropic/claude-sonnet-4-5-20251001,haiku=anthropic/claude-sonnet-4-5-20251001',
  )
  assert.equal(
    tierSpec({ providerID: 'anthropic', modelID: 'claude-opus-4-6' }, [...dated].reverse()),
    'opus=anthropic/claude-opus-4-6,sonnet=anthropic/claude-sonnet-4-5-20251001,haiku=anthropic/claude-sonnet-4-5-20251001',
  )
})

test('Bedrock dot-region prefixes (eu.anthropic., us.anthropic., etc.) stay scoped and never cross-route', () => {
  const bedrock = models('bedrock', [
    'eu.anthropic.claude-opus-4-5-20250901-v1:0',
    'eu.anthropic.claude-sonnet-4-5-20250929-v1:0',
    'us.anthropic.claude-sonnet-4-6-v1:0',
    'us.anthropic.claude-haiku-4-5-20251001-v1:0',
    'apac.anthropic.claude-haiku-4-5-20251001-v1:0',
    'global.anthropic.claude-haiku-4-5-20251001-v1:0',
    'anthropic.claude-haiku-4-5-20251001-v1:0',
  ])
  assert.equal(
    tierSpec({ providerID: 'bedrock', modelID: 'eu.anthropic.claude-opus-4-5-20250901-v1:0' }, bedrock),
    'opus=bedrock/eu.anthropic.claude-opus-4-5-20250901-v1:0,sonnet=bedrock/eu.anthropic.claude-sonnet-4-5-20250929-v1:0,haiku=bedrock/eu.anthropic.claude-sonnet-4-5-20250929-v1:0',
  )
  // Without any eu.anthropic.* siblings, never falls back to us.anthropic.*.
  assert.equal(
    tierSpec(
      { providerID: 'bedrock', modelID: 'eu.anthropic.claude-opus-4-5-20250901-v1:0' },
      models('bedrock', ['us.anthropic.claude-sonnet-4-5-20250929-v1:0', 'us.anthropic.claude-haiku-4-5-20251001-v1:0']),
    ),
    'bedrock/eu.anthropic.claude-opus-4-5-20250901-v1:0',
  )
})

test('non-Claude tier-named callers, tier names in slash prefixes, and @-delimited Vertex IDs are handled cleanly', () => {
  // Non-Claude caller containing "opus" never pairs with Claude siblings.
  assert.equal(
    tierSpec({ providerID: 'hf', modelID: 'opus-mt-en-de' }, models('hf', ['opus-mt-en-de', 'claude-sonnet-4-6', 'claude-haiku-4-5'])),
    'hf/opus-mt-en-de',
  )
  // Slash prefix containing "opus/" is not mistaken for the model's tier.
  assert.equal(
    tierSpec(
      { providerID: 'proxy', modelID: 'opus/claude-sonnet-4.6' },
      models('proxy', ['opus/claude-opus-4.6', 'opus/claude-sonnet-4.6', 'opus/claude-haiku-4.5']),
    ),
    'opus=proxy/opus/claude-sonnet-4.6,sonnet=proxy/opus/claude-sonnet-4.6,haiku=proxy/opus/claude-haiku-4.5',
  )
  // `@` delimiter (Vertex-style snapshots) matches the tier cleanly.
  assert.equal(
    tierSpec(
      { providerID: 'vertex', modelID: 'claude-opus@20250514' },
      models('vertex', ['claude-opus@20250514', 'claude-sonnet@20250514', 'claude-haiku@20250514']),
    ),
    'opus=vertex/claude-opus@20250514,sonnet=vertex/claude-sonnet@20250514,haiku=vertex/claude-haiku@20250514',
  )
})

test('canonical tail matching stays linear on adversarial catalog entries without backtracking', () => {
  const adversarial = 'claude-sonnet-4-5' + '-0'.repeat(45) + '-x'
  const start = performance.now()
  assert.equal(
    tierSpec({ providerID: 'anthropic', modelID: 'claude-opus-4-6' }, models('anthropic', ['claude-opus-4-6', adversarial, 'claude-sonnet-4-5'])),
    'opus=anthropic/claude-opus-4-6,sonnet=anthropic/claude-sonnet-4-5,haiku=anthropic/claude-sonnet-4-5',
  )
  assert.ok(performance.now() - start < 500)
})
