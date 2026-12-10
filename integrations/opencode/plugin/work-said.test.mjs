// What the 2.x work hook keeps per session for the session's model requests (work-said.ts).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { workSaid } from './work-said.ts'

test("a session's lines come back as one block, each distinct line once, in the order first said", () => {
  const said = workSaid()
  assert.equal(said.block('s'), undefined, 'told nothing yet')
  said.add('s', 'craft: a\ncraft: b')
  said.add('s', 'craft: a')
  said.add('s', 'craft: c\n\ncraft: b\n')
  assert.equal(said.block('s'), 'craft: a\ncraft: b\ncraft: c')
  assert.equal(said.block('s'), 'craft: a\ncraft: b\ncraft: c', 'reading keeps it')
})

test('an empty text records nothing, and one session never hears another', () => {
  const said = workSaid()
  said.add('s', '\n  \n')
  assert.equal(said.block('s'), undefined)
  said.add('t', 'craft: t')
  assert.equal(said.block('s'), undefined)
  assert.equal(said.block('t'), 'craft: t')
})

test('a dropped session is forgotten', () => {
  const said = workSaid()
  said.add('s', 'craft: a')
  said.add('t', 'craft: t')
  said.drop('s')
  assert.equal(said.block('s'), undefined)
  assert.equal(said.block('t'), 'craft: t', 'only that one')
})

test('past its bound the session least recently said to or asked of goes first', () => {
  const said = workSaid(2)
  said.add('a', 'craft: a')
  said.add('b', 'craft: b')
  said.block('a')
  said.add('c', 'craft: c')
  assert.equal(said.block('b'), undefined, 'b was the oldest once a was read')
  assert.equal(said.block('a'), 'craft: a')
  assert.equal(said.block('c'), 'craft: c')
  said.add('a', 'craft: again')
  said.add('d', 'craft: d')
  assert.equal(said.block('c'), undefined, 'adding to a session renews it too')
  assert.equal(said.block('a'), 'craft: a\ncraft: again')
})

test("a session's lines stop growing at their bound", () => {
  const said = workSaid(256, 2)
  said.add('s', 'craft: 1\ncraft: 2\ncraft: 3')
  said.add('s', 'craft: 4')
  assert.equal(said.block('s'), 'craft: 1\ncraft: 2')
})
