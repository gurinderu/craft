// The wildcard matcher of an agent file's patterns (wildcard.ts): `*` any run of characters, everything else itself.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { wildcard } from './wildcard.ts'

test('a pattern with no `*` matches only the name itself', () => {
  assert.equal(wildcard('read', 'read'), true)
  for (const name of ['reads', 'xread', 'rea', '', 'READ']) assert.equal(wildcard('read', name), false, name)
  assert.equal(wildcard('', ''), true)
  assert.equal(wildcard('', 'a'), false)
})

test('a leading `*` matches any start, a trailing one any end, both any place', () => {
  assert.equal(wildcard('*_search', 'iskron_search'), true)
  assert.equal(wildcard('*_search', 'iskron_search_x'), false)
  assert.equal(wildcard('search_*', 'search_nodes'), true)
  assert.equal(wildcard('search_*', 'my_search_nodes'), false)
  assert.equal(wildcard('*_search*', 'iskron_semantic_search'), true)
  assert.equal(wildcard('*_search*', 'websearch'), false)
  assert.equal(wildcard('*web*', 'web'), true)
  assert.equal(wildcard('*web*', 'brave_web_search'), true)
})

test('a `*` in the middle needs both sides in order, without overlap', () => {
  assert.equal(wildcard('a*b', 'ab'), true)
  assert.equal(wildcard('a*b', 'axxb'), true)
  assert.equal(wildcard('a*b', 'ba'), false)
  assert.equal(wildcard('ab*ba', 'aba'), false)
  assert.equal(wildcard('ab*ba', 'abba'), true)
  assert.equal(wildcard('a*bc*c', 'abc'), false)
  assert.equal(wildcard('a*bc*c', 'abcc'), true)
  assert.equal(wildcard('*_get_*_list', 'jira_get_x_list'), true)
  assert.equal(wildcard('*_get_*_list', 'jira_list_get_x'), false)
})

test('`*` alone and `**` match every name, the empty one included', () => {
  for (const pattern of ['*', '**', '***']) for (const name of ['', 'a', 'iskron_update']) assert.equal(wildcard(pattern, name), true, `${pattern} ${name}`)
  assert.equal(wildcard('a**b', 'ab'), true)
  assert.equal(wildcard('a**b', 'a'), false)
})

test('an empty name matches only a pattern that is empty or all `*`', () => {
  for (const pattern of ['a', '*a', 'a*', '*a*']) assert.equal(wildcard(pattern, ''), false, pattern)
})

test('every character but `*` is itself: regular-expression signs match only themselves', () => {
  assert.equal(wildcard('*.env', '/repo/.env'), true)
  assert.equal(wildcard('*.env', '/repo/xenv'), false)
  assert.equal(wildcard('*.env.*', '/repo/.env.local'), true)
  assert.equal(wildcard('*.env.*', '/repo/.envXlocal'), false)
  assert.equal(wildcard('a+b', 'a+b'), true)
  assert.equal(wildcard('a+b', 'aab'), false)
  assert.equal(wildcard('f(x)', 'f(x)'), true)
  assert.equal(wildcard('f(x)', 'fx'), false)
  assert.equal(wildcard('[ab]', 'a'), false)
  assert.equal(wildcard('a?c', 'abc'), false)
  assert.equal(wildcard('^a$', '^a$'), true)
})
