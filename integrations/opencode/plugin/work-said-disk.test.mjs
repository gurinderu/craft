// The 2.x work hook's record of what a session was told, on disk (work-said-disk.ts).
import { afterEach, test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { saidStore } from './work-said-disk.ts'

/** @type {string[]} */
const made = []
afterEach(() => {
  for (const dir of made.splice(0)) fs.rmSync(dir, { recursive: true, force: true })
})
const tmp = () => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-said-')))
  made.push(dir)
  return dir
}
/** Every file under `dir`, relative to it. @param {string} dir */
const files = dir => (fs.existsSync(dir) ? fs.readdirSync(dir, { recursive: true, encoding: 'utf8' }).sort() : [])

test("a session's lines are written as one file, a line each, and read back", () => {
  const home = tmp()
  const dir = path.join(home, '.craft/said')
  const store = saidStore(dir)
  store.write('ses_1', ['craft: a', 'craft: b'])
  assert.equal(fs.readFileSync(path.join(dir, 'ses_1'), 'utf8'), 'craft: a\ncraft: b\n')
  assert.deepEqual(store.read('ses_1'), ['craft: a', 'craft: b'])
  assert.deepEqual(saidStore(dir).read('ses_1'), ['craft: a', 'craft: b'], 'another instance reads the same file')
  assert.deepEqual(files(dir), ['ses_1'], 'no temporary file is left')
  assert.equal(fs.statSync(dir).mode & 0o777, 0o700, 'the directory is private')
  assert.equal(fs.statSync(path.join(dir, 'ses_1')).mode & 0o777, 0o600, 'the file is private')
})

test('a session never told reads as nothing, and a removed session has no file', () => {
  const dir = path.join(tmp(), 'said')
  const store = saidStore(dir)
  assert.deepEqual(store.read('ses_none'), [])
  store.write('ses_1', ['craft: a'])
  store.remove('ses_1')
  assert.deepEqual(files(dir), [])
  store.remove('ses_1')
})

test.each(['../evil', '..', 'a/b', '.hidden', 'ses.1', '', 'x'.repeat(129), 'ses 1'])('an id that is not an OpenCode id (%j) never becomes a path', id => {
  const root = tmp()
  const dir = path.join(root, 'said')
  const store = saidStore(dir)
  store.write(id, ['craft: a'])
  assert.deepEqual(files(root), [], 'nothing is written anywhere under the root')
  fs.mkdirSync(dir)
  fs.writeFileSync(path.join(root, 'evil'), 'craft: planted\n')
  assert.deepEqual(store.read(id), [], 'nothing is read either')
  store.remove(id)
  assert.equal(fs.existsSync(path.join(root, 'evil')), true, 'nothing outside is removed')
})

test('a file over its size bound, or one that is not a file, reads as nothing', () => {
  const dir = path.join(tmp(), 'said')
  fs.mkdirSync(dir, { recursive: true })
  fs.writeFileSync(path.join(dir, 'ses_big'), 'x'.repeat(64 * 1024 + 1))
  fs.mkdirSync(path.join(dir, 'ses_dir'))
  const store = saidStore(dir)
  assert.deepEqual(store.read('ses_big'), [])
  assert.deepEqual(store.read('ses_dir'), [])
})

test("a new session's first write prunes the files a day old, its own and fresh ones kept", () => {
  const dir = path.join(tmp(), 'said')
  let now = Date.now()
  const store = saidStore(dir, () => now)
  store.write('ses_old', ['craft: a'])
  store.write('ses_fresh', ['craft: a'])
  const day = 24 * 60 * 60 * 1000
  const at = (/** @type {string} */ name, /** @type {number} */ ms) => fs.utimesSync(path.join(dir, name), ms / 1000, ms / 1000)
  at('ses_old', now - day - 1)
  at('ses_fresh', now - day + 60_000)
  fs.writeFileSync(path.join(dir, 'ses_x.123.tmp'), '')
  at('ses_x.123.tmp', now - day - 1)
  store.write('ses_fresh', ['craft: a', 'craft: b'])
  assert.deepEqual(files(dir), ['ses_fresh', 'ses_old', 'ses_x.123.tmp'], 'a write to a known session prunes nothing')
  now += 1
  store.write('ses_new', ['craft: a'])
  assert.deepEqual(files(dir), ['ses_fresh', 'ses_new'])
})

test('a write that cannot be put in place leaves no temporary file behind', () => {
  const dir = path.join(tmp(), 'said')
  fs.mkdirSync(path.join(dir, 'ses_1', 'inside'), { recursive: true })
  saidStore(dir).write('ses_1', ['craft: a'])
  assert.deepEqual(files(dir), ['ses_1', 'ses_1/inside'])
})

test('an unwritable home is silence: nothing is thrown and nothing is read', () => {
  const root = tmp()
  fs.writeFileSync(path.join(root, 'home'), 'a file where the home should be')
  const store = saidStore(path.join(root, 'home/.craft/said'))
  store.write('ses_1', ['craft: a'])
  assert.deepEqual(store.read('ses_1'), [])
  store.remove('ses_1')
})
