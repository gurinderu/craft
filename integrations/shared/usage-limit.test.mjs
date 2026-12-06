// The usage-limit matcher (realm @nick/craft, node #299).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { usageLimitText } from './usage-limit.mjs'

// A sustained rate-limit refusal (realm @nick/craft, node #715): what the engine's agent says of
// it, and the host's error event for it, as the backend hands the event on.
const MAX_RATE = 'rate_limit_error: Claude Max rate limit reached. Wait a moment and try again.'
const MAX_RATE_EVENT =
  '{"error":{"data":{"isRetryable":false,"message":"Claude Max rate limit reached. Wait a moment and try again.","metadata":{"url":"https://gateway.example/v1/messages"},"responseBody":"{\\"type\\":\\"error\\"}"}},"type":"error"}'

test('usageLimitText: the limit messages are recognised', () => {
  for (const msg of [
    "You've hit your weekly limit - resets Oct 24, 5pm",
    "You've hit your limit",
    "You've hit your 5-hour limit",
    'Claude AI usage limit reached|1761300000',
    'You have reached your usage limit for Opus.',
    '5-hour limit reached - resets 3pm',
    'Weekly limit reached, resets Monday',
  ])
    assert.ok(usageLimitText(msg), msg)
})

test('usageLimitText: ordinary errors and review prose are not a limit', () => {
  for (const msg of [
    'agent died',
    'API Error: 429 rate limit exceeded, try again later',
    '429 Too Many Requests',
    'rate limited, resets in 30s',
    'Request rate limit reached for this model',
    "You've hit your rate limit",
    // Whole words: glued into a longer word, they say nothing.
    'xclaude max rate limit reached',
    'Claude Max rate limit reachedly',
    // The host's not-retryable flag is no limit by itself: it is false for a refused key too, and
    // a passing rate limit stays no stop with the flag beside it.
    '{"error":{"data":{"isRetryable":false,"message":"Invalid API key"},"type":"error"}',
    '{"error":{"data":{"isRetryable":false,"message":"Request rate limit reached for this model"},"type":"error"}',
    '{"error":{"data":{"isRetryable":true,"message":"You\'ve hit your rate limit. Try again in 30s"},"type":"error"}',
    '{"error":{"data":{"retry_after":3600},"type":"error"}',
    'craft-log-run FAILED: boom',
    'subagent completed without calling StructuredOutput',
    "agent type 'craft:rust-reviewer' not found",
    'memory limit exceeded while compiling',
    'the handler has no rate limit on login attempts',
    'the cache resets every hour',
    'budget exhausted (spent 3000 of 3000)',
    '',
    null,
  ])
    assert.equal(usageLimitText(msg), '', String(msg))
})

test('usageLimitText: the matching line, collapsed and bounded', () => {
  assert.equal(usageLimitText("Error:\n  You've hit   your weekly limit\nstack"), "You've hit your weekly limit")
  assert.equal(usageLimitText(`You've hit your weekly limit ${'x'.repeat(400)}`).length, 200)
})

test('usageLimitText: a sustained rate-limit refusal is recognised by its words', () => {
  assert.equal(usageLimitText(MAX_RATE), MAX_RATE)
  assert.equal(usageLimitText(`agent failed\n${MAX_RATE}`), MAX_RATE)
  assert.equal(usageLimitText(MAX_RATE_EVENT), MAX_RATE_EVENT.slice(0, 200), "the host's error event, cut as every line is")
  assert.ok(usageLimitText(MAX_RATE_EVENT).includes('"message":"Claude Max rate limit reached. Wait a moment and try again."'))
  assert.equal(usageLimitText('claude max rate limit reached'), 'claude max rate limit reached', 'whatever the case of its words')
})
