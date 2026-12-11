// What the 2.x work hook keeps per session for the session's model requests (work-said.ts).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { workSaid } from './work-said.ts'
import { MAX_BYTES } from './work-said-disk.ts'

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
  const said = workSaid(undefined, 2)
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
  const said = workSaid(undefined, 256, 2)
  said.add('s', 'craft: 1\ncraft: 2\ncraft: 3')
  said.add('s', 'craft: 4')
  assert.equal(said.block('s'), 'craft: 1\ncraft: 2')
})

/** A store in memory that counts its writes, as work-said-disk.ts's would keep them. */
function fakeStore() {
  /** @type {Map<string, string[] | null>} */
  const files = new Map()
  /** @type {string[]} */
  const touched = []
  let writes = 0
  let reads = 0
  return {
    files,
    touched,
    writes: () => writes,
    reads: () => reads,
    read: (/** @type {string} */ s) => {
      reads++
      const lines = files.get(s)
      return lines === undefined ? [] : lines
    },
    touch: (/** @type {string} */ s) => {
      touched.push(s)
      return files.has(s)
    },
    write: (/** @type {string} */ s, /** @type {readonly string[]} */ lines) => {
      writes++
      files.set(s, [...lines])
    },
    remove: (/** @type {string} */ s) => {
      files.delete(s)
    },
  }
}

test('a fresh record over the same store hears what a session was told before', () => {
  const store = fakeStore()
  workSaid(store).add('s', 'craft: a\ncraft: b')
  const restarted = workSaid(store)
  assert.equal(restarted.block('s'), 'craft: a\ncraft: b')
  restarted.add('s', 'craft: b\ncraft: c')
  assert.deepEqual(store.files.get('s'), ['craft: a', 'craft: b', 'craft: c'], 'what it adds joins what was there')
})

test('the store is written only when a line is new, and read once per session', () => {
  const store = fakeStore()
  const said = workSaid(store)
  said.add('s', 'craft: a')
  said.add('s', 'craft: a')
  assert.equal(store.writes(), 1)
  said.block('s')
  said.block('t')
  said.block('t')
  assert.equal(store.reads(), 2, 'one read for s, one for t, then the memory answers')
  assert.equal(said.block('t'), undefined)
})

test("a dropped session's file goes too", () => {
  const store = fakeStore()
  const said = workSaid(store)
  said.add('s', 'craft: a')
  said.drop('s')
  assert.equal(store.files.has('s'), false)
  assert.equal(workSaid(store).block('s'), undefined)
})

test('a line said once goes to the next read only, and never into the block or the store', () => {
  const store = fakeStore()
  const said = workSaid(store)
  said.add('s', 'craft: sticky')
  said.once('s', 'craft: tell the user: x.')
  assert.equal(said.block('s'), 'craft: sticky')
  assert.equal(said.takeOnce('s'), 'craft: tell the user: x.')
  assert.equal(said.takeOnce('s'), undefined, 'taken, it is gone')
  assert.deepEqual(store.files.get('s'), ['craft: sticky'])
  said.once('t', 'craft: tell the user: y.')
  said.drop('t')
  assert.equal(said.takeOnce('t'), undefined, 'a dropped session loses it too')
  said.once('u', '  \n')
  assert.equal(said.takeOnce('u'), undefined, 'an empty one is nothing')
})

test('the lines read from the store keep their bound', () => {
  const store = fakeStore()
  store.files.set('s', ['craft: 1', 'craft: 2', 'craft: 2', '', 'craft: 3'])
  assert.equal(workSaid(store, 256, 2).block('s'), 'craft: 1\ncraft: 2')
})

test('a session whose record could not be read is told from memory, and its file is never overwritten', () => {
  const store = fakeStore()
  store.files.set('s', null)
  const said = workSaid(store)
  assert.equal(said.block('s'), undefined)
  said.add('s', 'craft: a')
  assert.equal(said.block('s'), 'craft: a')
  assert.equal(store.writes(), 0)
  said.drop('s')
  said.add('s', 'craft: b')
  assert.equal(store.writes(), 1, 'dropped, the file is gone and the session may be written again')
})

test("a session's lines keep within the size the store can read back", () => {
  const said = workSaid(undefined, 256, 64, 10)
  said.add('s', 'craft: 1\ncraft: 22\ncraft: 3')
  assert.equal(said.block('s'), 'craft: 1', 'each line counts with its newline')
  said.add('s', 'x')
  assert.equal(said.block('s'), 'craft: 1', 'the lines kept count with their newlines too')
})

test("a told session's file is touched when its block is read, at most once an hour", () => {
  const store = fakeStore()
  let now = 0
  const said = workSaid(store, 256, 64, undefined, () => now)
  said.add('s', 'craft: a')
  said.block('s')
  said.block('s')
  now = 60 * 60 * 1000 - 1
  said.block('s')
  assert.deepEqual(store.touched, ['s'])
  now = 60 * 60 * 1000 + 1
  said.block('s')
  said.block('t')
  assert.deepEqual(store.touched, ['s', 's'], 'an untold session is not touched')
})

test('an unreadable session stays unwritten after memory evicts it, for the guard goes with its lines', () => {
  const store = fakeStore()
  store.files.set('s', null)
  const said = workSaid(store, 1)
  said.add('s', 'craft: a')
  said.add('t', 'craft: t')
  said.add('s', 'craft: b')
  assert.equal(store.files.get('s'), null, 'never overwritten')
  assert.deepEqual(store.files.get('t'), ['craft: t'])
})

test('a file that could not be read is read again on the next use, and once it reads the two are joined and written', () => {
  const store = fakeStore()
  store.files.set('s', null)
  const said = workSaid(store)
  said.add('s', 'craft: mine')
  assert.equal(said.block('s'), 'craft: mine')
  store.files.set('s', ['craft: theirs'])
  assert.equal(said.block('s'), 'craft: theirs\ncraft: mine', "the file's lines were said first")
  assert.deepEqual(store.files.get('s'), ['craft: theirs', 'craft: mine'])
  const reads = store.reads()
  said.block('s')
  said.add('s', 'craft: later')
  assert.equal(store.reads(), reads, 'healed, it is not read again')
  assert.deepEqual(store.files.get('s'), ['craft: theirs', 'craft: mine', 'craft: later'], 'and is written again')
  const healed = fakeStore()
  healed.files.set('s', null)
  const again = workSaid(healed)
  again.add('s', 'craft: mine')
  healed.files.delete('s')
  again.block('s')
  assert.deepEqual(healed.files.get('s'), ['craft: mine'], 'a file pruned meanwhile is written from memory')
})

test('a file pruned while its session is in use is written again when the session touches it', () => {
  const store = fakeStore()
  let now = 0
  const said = workSaid(store, 256, 64, undefined, () => now)
  said.add('s', 'craft: a')
  said.block('s')
  store.files.delete('s')
  now = 2 * 60 * 60 * 1000
  said.block('s')
  assert.deepEqual(store.files.get('s'), ['craft: a'])
})

test('a session whose file cannot be read is not touched', () => {
  const store = fakeStore()
  store.files.set('s', null)
  const said = workSaid(store)
  said.add('s', 'craft: a')
  said.block('s')
  assert.deepEqual(store.touched, [])
})

test('lines are bounded by their bytes, not their characters', () => {
  const said = workSaid(undefined, 256, 64, 10)
  said.add('s', 'é'.repeat(5))
  assert.equal(said.block('s'), undefined, 'five characters, eleven bytes with the newline')
  said.add('s', 'é'.repeat(4))
  assert.equal(said.block('s'), 'é'.repeat(4))
})

test("by default a session's lines are bounded by the store's own size", () => {
  const said = workSaid()
  said.add('s', 'x'.repeat(MAX_BYTES))
  assert.equal(said.block('s'), undefined, 'with its newline it would not be read back')
  said.add('s', 'x'.repeat(MAX_BYTES - 1))
  assert.equal(said.block('s')?.length, MAX_BYTES - 1)
})

test("a file that fills the bounds when it is joined never pushes out memory's lines: they keep their room", () => {
  const store = fakeStore()
  store.files.set('s', null)
  const said = workSaid(store, 256, 2)
  said.add('s', 'craft: mine')
  store.files.set('s', ['craft: a', 'craft: b', 'craft: mine'])
  assert.equal(said.block('s'), 'craft: a\ncraft: mine')
  const shared = fakeStore()
  shared.files.set('s', null)
  const both = workSaid(shared, 256, 2)
  both.add('s', 'craft: mine')
  shared.files.set('s', ['craft: mine', 'craft: a'])
  assert.equal(both.block('s'), 'craft: mine\ncraft: a', "a line both hold takes no room of the file's, and keeps its place")
  const bytes = fakeStore()
  bytes.files.set('s', null)
  const small = workSaid(bytes, 256, 64, 21)
  small.add('s', 'craft: mine')
  bytes.files.set('s', ['craft: aaaaa', 'craft: b'])
  assert.equal(small.block('s'), 'craft: b\ncraft: mine', 'a file line too big for the room left is passed over, not memory')
})

test('a second one-shot line before the next read joins the first instead of replacing it', () => {
  const said = workSaid()
  said.once('s', 'craft: tell the user: x.')
  said.once('s', 'craft: tell the user: y.')
  said.once('s', 'craft: tell the user: x.')
  assert.equal(said.takeOnce('s'), 'craft: tell the user: x.\ncraft: tell the user: y.')
})

test('a file joined once it reads is written back within the bounds, and not at all when it lacks no line', () => {
  const store = fakeStore()
  store.files.set('s', null)
  const said = workSaid(store, 256, 2)
  said.add('s', 'craft: mine')
  store.files.set('s', ['craft: a', 'craft: b'])
  said.block('s')
  assert.deepEqual(store.files.get('s'), ['craft: a', 'craft: mine'], 'the line count holds on the write too')
  const bytes = fakeStore()
  bytes.files.set('s', null)
  const small = workSaid(bytes, 256, 64, 21)
  small.add('s', 'craft: mine')
  bytes.files.set('s', ['craft: aaaaa', 'craft: b'])
  small.block('s')
  assert.deepEqual(bytes.files.get('s'), ['craft: b', 'craft: mine'], 'and the size')
  const same = fakeStore()
  same.files.set('s', null)
  const both = workSaid(same, 256, 2)
  both.add('s', 'craft: mine')
  same.files.set('s', ['craft: a', 'craft: b', 'craft: mine'])
  const writes = same.writes()
  assert.equal(both.block('s'), 'craft: a\ncraft: mine')
  assert.equal(same.writes(), writes, 'a file holding every line memory holds is not written again')
  assert.deepEqual(same.files.get('s'), ['craft: a', 'craft: b', 'craft: mine'])
})
