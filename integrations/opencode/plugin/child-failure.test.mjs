// What a failed child's error carries apart from its words, in the marks the binary reads (realm @nick/craft, node
// #639): the provider's status and the codes its body names.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { failureKind } from './child-failure.ts'

test('the kind is the type, then the status, then each code the body names once', () => {
  const deepseek = '{"error":{"message":"Insufficient Balance","type":"insufficient_balance_error","param":null,"code":"invalid_request_error"}}'
  assert.equal(failureKind('provider.quota', { status: 402, body: deepseek }), 'provider.quota; status 402; insufficient_balance_error; invalid_request_error')
  const openai = '{"error":{"type":"insufficient_quota","code":"insufficient_quota"}}'
  assert.equal(failureKind('provider.quota', { status: 429, body: openai }), 'provider.quota; status 429; insufficient_quota')
  // A body wrapped in a list, its error's code a number and its status a word: no code.
  const wrapped = '[{"error":{"code":429,"message":"Quota exceeded for metric","status":"RESOURCE_EXHAUSTED"}}]'
  assert.equal(failureKind('provider.quota', { status: 429, body: wrapped }), 'provider.quota; status 429')
  // The first item of a list read for its codes.
  const listed = '[{"error":{"type":"insufficient_quota","message":"m"}},{"error":{"type":"other"}}]'
  assert.equal(failureKind('provider.quota', { status: 429, body: listed }), 'provider.quota; status 429; insufficient_quota')
  // A body whose error is at its top, as OpenCode Zen's are.
  assert.equal(failureKind('provider.quota', { body: '{"type":"CreditLimitExceeded","message":"m"}' }), 'provider.quota; CreditLimitExceeded')
})

test('nothing beside the type is said when the error carries nothing readable', () => {
  assert.equal(failureKind('provider.no-route'), 'provider.no-route')
  assert.equal(failureKind('unknown', { status: 0, body: 'not json' }), 'unknown')
  assert.equal(failureKind('x', { status: 402.5, body: '{"error":"a plain string"}' }), 'x')
  // A code that could close the kind or start another mark is not said; the type itself is not said twice.
  assert.equal(failureKind('x', { body: '{"error":{"code":"a) b","type":"x"}}' }), 'x')
  assert.equal(failureKind('x', { body: '{"error":{"code":"a;b"}}' }), 'x')
})
