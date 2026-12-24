// What a failed child's error carries apart from its words, in the marks the binary reads (realm @nick/craft, node
// #639): the provider's status and the codes its body names.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { failureKind, isPage } from './child-failure.ts'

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

// The messages the binary's tests read from the same file and take the stop of
// (`cli/bin/craft/src/run/outcome_provider_tests.rs`), so what the plugin says and what the binary reads are one.
test('each case of child-failure-cases.json is the message a child failed so throws', async () => {
  const { readFile } = await import('node:fs/promises')
  const { ChildSessionFailed } = await import('./host.ts')
  /** @type {{ type: string, detail: string, side: { status: number, body: string }, message: string }[]} */
  const cases = JSON.parse(await readFile(new URL('./child-failure-cases.json', import.meta.url), 'utf8'))
  assert.equal(cases.length, 14)
  for (const c of cases) assert.equal(new ChildSessionFailed(c.type, c.detail, c.side).message, c.message)
})

// A proxy's page in the provider's place is said `page`, whatever its case and the whitespace before it; JSON or text
// that quotes `<html` is not (realm @nick/craft, node #923).
test('a body that is an HTML page is marked page in the kind', () => {
  assert.equal(failureKind('provider.auth', { status: 403, body: '\n  <!DOCTYPE html><html></html>' }), 'provider.auth; status 403; page')
  assert.equal(failureKind('provider.invalid-request', { status: 404, body: '<HTML><BODY>nginx</BODY></HTML>' }), 'provider.invalid-request; status 404; page')
  assert.equal(failureKind('provider.auth', { status: 401, body: '{"error":"<html> quoted"}' }), 'provider.auth; status 401')
  assert.equal(isPage('not found: <html>'), false)
  // Any markup first is a page — an XML prolog, a comment, a bare <head>, a byte-order mark before it —; JSON never opens with <.
  for (const body of [
    '<?xml version="1.0"?><html></html>',
    '<!-- cf --><html></html>',
    ' <head><title>403</title></head>',
    '\uFEFF<html></html>',
    '\uFEFF \n<p>x</p>',
  ])
    assert.equal(isPage(body), true, JSON.stringify(body))
  for (const body of ['', '  ', '\uFEFF{"a":1}', 'text <html>']) assert.equal(isPage(body), false, JSON.stringify(body))
  assert.equal(isPage(undefined), false)
})

// A document whose root is <error> is the provider's own answer, as the binary's `stream::is_page` reads it; many
// comments before a page are read in linear time.
test('an error document is no page, whatever precedes its root', () => {
  for (const body of [
    '<error>x</error>',
    ' \uFEFF<Error code="1"/>',
    '<?xml version="1.0"?>\n<Error><Code>X</Code></Error>',
    '<!-- a --> <?xml version="1.0"?><!--\n<html>\n--><ERROR>x</ERROR>',
    '<error',
  ])
    assert.equal(isPage(body), false, JSON.stringify(body))
  for (const body of [
    '<errors>x</errors>',
    '<error-page>x</error-page>',
    '<?xml version="1.0"?><html><error>x</error></html>',
    '<!-- a --><html><!-- b --><error>x</error></html>',
    '<!-- <error>x</error>',
    '<?xml version="1.0"',
    '<?xml version="1.0"?>',
    '<p><error>x</error></p>',
    '<!-- a -->'.repeat(5000) + '<html>',
  ])
    assert.equal(isPage(body), true, JSON.stringify(body.slice(0, 80)))
})
