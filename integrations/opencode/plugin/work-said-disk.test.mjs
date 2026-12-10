// The 2.x work hook's record of what a session was told, on disk (work-said-disk.ts).
import { afterEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import { syncBuiltinESMExports } from 'node:module'
import os from 'node:os'
import path from 'node:path'
import { MAX_BYTES, saidStore, trusted } from './work-said-disk.ts'
import { healable, trustedDir, trustedHome } from './work-said-dir.ts'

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
  assert.equal(fs.statSync(path.join(home, '.craft')).mode & 0o777, 0o700, 'and ~/.craft, when the store makes it')
  assert.equal(fs.statSync(path.join(dir, 'ses_1')).mode & 0o777, 0o600, 'the file is private')
})

test('a session never told reads as nothing, and a removed session has no file', () => {
  const dir = path.join(tmp(), '.craft', 'said')
  const store = saidStore(dir)
  assert.deepEqual(store.read('ses_none'), [])
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  assert.deepEqual(store.read('ses_none'), [], 'with the directory there too')
  store.write('ses_1', ['craft: a'])
  store.remove('ses_1')
  assert.deepEqual(files(dir), [])
  store.remove('ses_1')
})

test.each(['../evil', '..', 'a/b', '.hidden', 'ses.1', '', 'x'.repeat(129), 'ses 1'])('an id that is not an OpenCode id (%j) never becomes a path', id => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  const store = saidStore(dir)
  store.write(id, ['craft: a'])
  assert.deepEqual(files(root), [], 'nothing is written anywhere under the root')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  const evil = path.join(dir, '..', 'evil')
  fs.writeFileSync(evil, 'craft: planted\n')
  assert.equal(store.read(id), null, 'nothing is read either')
  store.remove(id)
  assert.equal(fs.existsSync(evil), true, 'nothing outside is removed')
})

test('a file over its size bound, one that is not a file, or one others may write cannot be read: null, not nothing', () => {
  const dir = path.join(tmp(), '.craft', 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  fs.writeFileSync(path.join(dir, 'ses_big'), 'x'.repeat(MAX_BYTES + 1), { mode: 0o600 })
  fs.mkdirSync(path.join(dir, 'ses_dir'))
  fs.writeFileSync(path.join(dir, 'ses_open'), 'craft: planted\n', { mode: 0o666 })
  fs.chmodSync(path.join(dir, 'ses_open'), 0o620)
  fs.writeFileSync(path.join(dir, 'ses_locked'), 'craft: a\n', { mode: 0o000 })
  const store = saidStore(dir)
  assert.equal(store.read('ses_big'), null)
  assert.equal(store.read('ses_dir'), null)
  assert.equal(store.read('ses_open'), null, 'a group-writable file is not trusted')
  if (process.getuid?.() !== 0) assert.equal(store.read('ses_locked'), null, 'an unreadable file')
})

test('a record past the size bound is never written, so what is on disk can always be read back', () => {
  const dir = path.join(tmp(), '.craft', 'said')
  const store = saidStore(dir)
  store.write('ses_1', ['craft: a'])
  store.write('ses_1', ['craft: a', 'x'.repeat(MAX_BYTES)])
  assert.deepEqual(store.read('ses_1'), ['craft: a'], 'the last record that fits stands')
})

test("a session's file is touched to now, so a session still in use is not pruned", () => {
  const dir = path.join(tmp(), '.craft', 'said')
  const store = saidStore(dir)
  store.write('ses_1', ['craft: a'])
  const old = (Date.now() - 2 * 24 * 60 * 60 * 1000) / 1000
  fs.utimesSync(path.join(dir, 'ses_1'), old, old)
  store.touch('ses_1')
  assert.ok(Date.now() - fs.statSync(path.join(dir, 'ses_1')).mtimeMs < 60_000)
  store.write('ses_2', ['craft: b'])
  assert.deepEqual(files(dir), ['ses_1', 'ses_2'])
  store.touch('../ses_1')
  store.touch('ses_none')
  assert.deepEqual(files(dir), ['ses_1', 'ses_2'], 'touching makes no file')
})

test('a prune that fails still lets the write through', () => {
  const dir = path.join(tmp(), '.craft', 'said')
  const store = saidStore(dir, () => {
    throw new Error('no clock')
  })
  store.write('ses_1', ['craft: a'])
  assert.deepEqual(store.read('ses_1'), ['craft: a'])
})

test("a new session's first write prunes the files a day old, its own and fresh ones kept", () => {
  const dir = path.join(tmp(), '.craft', 'said')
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
  const dir = path.join(tmp(), '.craft', 'said')
  fs.mkdirSync(path.join(dir, 'ses_1', 'inside'), { recursive: true, mode: 0o700 })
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
  store.touch('ses_1')
})

test('only a plain file of this user, no one else may write, within the size bound is trusted', () => {
  const file = { isFile: () => true, size: 10, mode: 0o100600, uid: 1000 }
  assert.equal(trusted(file, 1000), true)
  assert.equal(trusted({ ...file, uid: 1001 }, 1000), false, 'another owner')
  assert.equal(trusted({ ...file, isFile: () => false }, 1000), false, 'not a file')
  assert.equal(trusted({ ...file, mode: 0o100602 }, 1000), false, 'others may write it')
  assert.equal(trusted({ ...file, size: MAX_BYTES + 1 }, 1000), false, 'past the bound')
  const mine = process.getuid?.()
  if (mine !== undefined) {
    assert.equal(trusted({ ...file, uid: mine }), true, 'by default, the owner is this user')
    assert.equal(trusted({ ...file, uid: mine + 1 }), false, 'and another is refused')
  }
  assert.equal(trusted({ ...file, uid: 1001, mode: 0o100666 }, null), true, 'where there are no uids, neither the owner nor the mode is asked')
})

test('a record whose directory cannot be searched is unreadable, not missing', () => {
  if (process.getuid?.() === 0) return
  const dir = path.join(tmp(), '.craft', 'said')
  const store = saidStore(dir)
  store.write('ses_1', ['craft: a'])
  fs.chmodSync(dir, 0o000)
  try {
    assert.equal(store.read('ses_1'), null)
  } finally {
    fs.chmodSync(dir, 0o700)
  }
})

test('touching a crafted id changes nothing outside the directory', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  const evil = path.join(dir, '..', 'evil')
  fs.writeFileSync(evil, '')
  const old = (Date.now() - 2 * 24 * 60 * 60 * 1000) / 1000
  fs.utimesSync(evil, old, old)
  saidStore(dir).touch('../evil')
  assert.equal(Math.round(fs.statSync(evil).mtimeMs / 1000), Math.round(old))
})

test("a symlink at a session's path is neither read nor touched through", () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  const secret = path.join(root, 'secret')
  fs.writeFileSync(secret, 'craft: secret\n', { mode: 0o600 })
  const old = (Date.now() - 2 * 24 * 60 * 60 * 1000) / 1000
  fs.utimesSync(secret, old, old)
  fs.symlinkSync(secret, path.join(dir, 'ses_1'))
  const store = saidStore(dir)
  assert.equal(store.read('ses_1'), null)
  store.touch('ses_1')
  assert.equal(Math.round(fs.statSync(secret).mtimeMs / 1000), Math.round(old), 'the target keeps its time')
})

test('a record of exactly the size bound is written and read back', () => {
  const dir = path.join(tmp(), '.craft', 'said')
  const store = saidStore(dir)
  const line = 'x'.repeat(MAX_BYTES - 1)
  store.write('ses_1', [line])
  assert.equal(fs.statSync(path.join(dir, 'ses_1')).size, MAX_BYTES)
  assert.deepEqual(store.read('ses_1'), [line])
})

test('a record is bounded by its bytes, not its characters', () => {
  const dir = path.join(tmp(), '.craft', 'said')
  const store = saidStore(dir)
  store.write('ses_1', ['é'.repeat(MAX_BYTES / 2)])
  assert.equal(fs.existsSync(path.join(dir, 'ses_1')), false, 'twice the bytes of its characters, past the bound')
})

test('touch says whether there was a file to mark', () => {
  const dir = path.join(tmp(), '.craft', 'said')
  const store = saidStore(dir)
  assert.equal(store.touch('ses_1'), false)
  store.write('ses_1', ['craft: a'])
  assert.equal(store.touch('ses_1'), true)
  assert.equal(store.touch('../ses_1'), false)
})

test("a FIFO at a session's path is refused at once, never opened to wait on", () => {
  if (process.platform === 'win32') return
  const dir = path.join(tmp(), '.craft', 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  execFileSync('mkfifo', ['-m', '600', path.join(dir, 'ses_1')])
  assert.equal(saidStore(dir).read('ses_1'), null)
})

test("a link at a session's path is refused before it is opened, whatever the platform can say on open", () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  fs.writeFileSync(path.join(root, 'secret'), 'craft: secret\n', { mode: 0o600 })
  fs.symlinkSync(path.join(root, 'secret'), path.join(dir, 'ses_1'))
  fs.writeFileSync(path.join(dir, 'ses_2'), 'craft: a\n', { mode: 0o600 })
  const open = fs.openSync
  /** @type {string[]} */
  const opened = []
  const spy = (/** @type {any[]} */ ...args) => {
    opened.push(String(args[0]))
    return /** @type {any} */ (open)(...args)
  }
  fs.openSync = /** @type {any} */ (spy)
  syncBuiltinESMExports()
  try {
    assert.equal(saidStore(dir).read('ses_1'), null)
    saidStore(dir).read('ses_none')
    assert.deepEqual(saidStore(dir).read('ses_2'), ['craft: a'])
  } finally {
    fs.openSync = open
    syncBuiltinESMExports()
  }
  assert.deepEqual(opened, [path.join(dir, 'ses_2')], 'only the plain file is opened: the spy sees the store')
})

test('only a real directory of this user, no one else may write, is trusted to hold the records', () => {
  const dir = { isDirectory: () => true, isSymbolicLink: () => false, mode: 0o40700, uid: 1000 }
  assert.equal(trustedDir(dir, 1000), true)
  assert.equal(trustedDir({ ...dir, uid: 1001 }, 1000), false, 'another owner')
  assert.equal(trustedDir({ ...dir, mode: 0o40770 }, 1000), false, 'its group may write')
  assert.equal(trustedDir({ ...dir, mode: 0o40702 }, 1000), false, 'anyone may write')
  assert.equal(trustedDir({ ...dir, isDirectory: () => false }, 1000), false, 'not a directory')
  assert.equal(trustedDir({ ...dir, isSymbolicLink: () => true }, 1000), false, 'a link')
  assert.equal(trustedDir({ ...dir, uid: 1001, mode: 0o40777 }, null), true, 'where there are no uids, neither the owner nor the mode is asked')
  assert.equal(trustedDir({ ...dir, isSymbolicLink: () => true }, null), false, 'but a link never is')
  const mine = process.getuid?.()
  if (mine !== undefined) assert.equal(trustedDir({ ...dir, uid: mine + 1 }), false, 'by default, the owner is this user')
})

/** A chmod the platform refuses, as it would for a directory not this user's. */
const refused = () => {
  throw new Error('EPERM')
}

/**
 * A store whose directory is `dir`, told `ses_1` before the directory was spoiled by `spoil`; one that cannot heal
 * what `spoil` did.
 * @param {(dir: string, root: string) => void} spoil
 */
function spoiled(spoil) {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  saidStore(dir).write('ses_1', ['craft: a'])
  spoil(dir, root)
  return { dir, root, store: saidStore(dir, undefined, undefined, () => undefined, refused) }
}

test('a records directory that others may write and that cannot be made private is left alone: nothing is read, written, touched or removed', () => {
  const { dir, store } = spoiled(d => fs.chmodSync(d, 0o770))
  assert.equal(store.read('ses_1'), null)
  store.write('ses_1', ['craft: planted'])
  store.write('ses_2', ['craft: b'])
  assert.equal(store.touch('ses_1'), false)
  store.remove('ses_1')
  assert.deepEqual(files(dir), ['ses_1'])
  assert.equal(fs.readFileSync(path.join(dir, 'ses_1'), 'utf8'), 'craft: a\n')
})

test('a records directory that is a link is left alone, and nothing is written where it points', () => {
  const { dir, root, store } = spoiled((d, r) => {
    fs.renameSync(d, path.join(r, 'elsewhere'))
    fs.symlinkSync(path.join(r, 'elsewhere'), d)
  })
  assert.equal(store.read('ses_1'), null)
  store.write('ses_2', ['craft: b'])
  assert.equal(store.touch('ses_1'), false)
  store.remove('ses_1')
  assert.deepEqual(files(path.join(root, 'elsewhere')), ['ses_1'])
  assert.equal(fs.lstatSync(dir).isSymbolicLink(), true)
})

test('a records path that is a file is left alone', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(path.dirname(dir), { recursive: true, mode: 0o700 })
  fs.writeFileSync(dir, 'not a directory', { mode: 0o600 })
  const store = saidStore(dir)
  assert.equal(store.read('ses_1'), null)
  store.write('ses_1', ['craft: a'])
  assert.equal(store.touch('ses_1'), false)
  assert.equal(fs.readFileSync(dir, 'utf8'), 'not a directory')
})

test('a records directory that cannot be looked at is left alone, not taken for one not made yet', () => {
  if (process.getuid?.() === 0) return
  const root = tmp()
  const parent = path.join(root, 'craft')
  const dir = path.join(parent, 'said')
  saidStore(dir).write('ses_1', ['craft: a'])
  fs.chmodSync(parent, 0o000)
  try {
    assert.equal(saidStore(dir).read('ses_1'), null)
  } finally {
    fs.chmodSync(parent, 0o700)
  }
})

test('a records directory whose parent others may write, and that cannot be made private, is left alone, for they could swap it between a check and its use', () => {
  const root = tmp()
  const parent = path.join(root, 'craft')
  const dir = path.join(parent, 'said')
  saidStore(dir).write('ses_1', ['craft: a'])
  fs.chmodSync(parent, 0o770)
  const store = saidStore(dir, undefined, undefined, () => undefined, refused)
  assert.equal(store.read('ses_1'), null)
  store.write('ses_2', ['craft: b'])
  assert.equal(store.touch('ses_1'), false)
  store.remove('ses_1')
  assert.deepEqual(files(dir), ['ses_1'])
})

test('a records directory reached through a parent that is a link is left alone', () => {
  const root = tmp()
  const real = path.join(root, 'real')
  saidStore(path.join(real, 'said')).write('ses_1', ['craft: a'])
  fs.symlinkSync(real, path.join(root, 'craft'))
  const store = saidStore(path.join(root, 'craft', 'said'))
  assert.equal(store.read('ses_1'), null)
  store.write('ses_2', ['craft: b'])
  assert.deepEqual(files(path.join(real, 'said')), ['ses_1'])
})

test('a home others may write is no fence either: the records under it are left alone, as OpenSSH leaves a key there', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  saidStore(dir).write('ses_1', ['craft: a'])
  fs.chmodSync(root, 0o770)
  fs.chmodSync(path.join(root, '.craft'), 0o775)
  fs.chmodSync(dir, 0o775)
  try {
    const store = saidStore(dir)
    assert.equal(store.read('ses_1'), null)
    store.write('ses_2', ['craft: b'])
    assert.deepEqual(files(dir), ['ses_1'])
    assert.equal(fs.statSync(path.join(root, '.craft')).mode & 0o777, 0o775, 'nothing under an untrusted home is healed')
    assert.equal(fs.statSync(dir).mode & 0o777, 0o775)
    assert.equal(fs.statSync(root).mode & 0o777, 0o770, 'nor the home')
  } finally {
    fs.chmodSync(root, 0o700)
  }
})

test("the home is this user's or root's, writable by no one else, and may be reached through a link", () => {
  const home = { isDirectory: () => true, mode: 0o40750, uid: 1000 }
  assert.equal(trustedHome(home, 1000), true)
  assert.equal(trustedHome({ ...home, uid: 0 }, 1000), true, "root's")
  assert.equal(trustedHome({ ...home, uid: 1001 }, 1000), false, "another user's")
  assert.equal(trustedHome({ ...home, mode: 0o40770 }, 1000), false, 'its group may write')
  assert.equal(trustedHome({ ...home, isDirectory: () => false }, 1000), false, 'not a directory')
  assert.equal(trustedHome({ ...home, uid: 1001, mode: 0o40777 }, null), true, 'where there are no uids, neither is asked')
  const mine = process.getuid?.()
  if (mine !== undefined) assert.equal(trustedHome({ ...home, uid: mine + 1 }), false, 'by default, the owner is this user')
  const root = tmp()
  fs.symlinkSync(root, path.join(os.tmpdir(), `craft-home-link-${path.basename(root)}`))
  made.push(path.join(os.tmpdir(), `craft-home-link-${path.basename(root)}`))
  const dir = path.join(os.tmpdir(), `craft-home-link-${path.basename(root)}`, '.craft', 'said')
  saidStore(dir).write('ses_1', ['craft: a'])
  assert.deepEqual(saidStore(dir).read('ses_1'), ['craft: a'], 'a home reached through a link still holds them')
})

test('a records directory left alone is said once, naming it, and a trusted one never', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  /** @type {string[]} */
  const said = []
  saidStore(dir, undefined, undefined, line => said.push(line)).write('ses_1', ['craft: a'])
  assert.equal(said.length, 0, 'a trusted directory is never said')
  fs.renameSync(dir, path.join(root, 'elsewhere'))
  fs.symlinkSync(path.join(root, 'elsewhere'), dir)
  /** @type {string[]} */
  const sessions = []
  const store = saidStore(dir, undefined, undefined, (line, session) => {
    said.push(line)
    sessions.push(session)
  })
  store.read('ses_1')
  store.write('ses_2', ['craft: b'])
  store.touch('ses_1')
  assert.equal(said.length, 1)
  assert.deepEqual(sessions, ['ses_1'], 'naming the session it was said in')
  assert.ok(said[0]?.startsWith('craft: tell the user: '), said[0])
  assert.ok(said[0]?.includes(dir), said[0])
})

test('a ~/.craft and a records directory an older craft made 0775 are made private, and the record persists across a restart', () => {
  const root = tmp()
  const craft = path.join(root, '.craft')
  const dir = path.join(craft, 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  fs.chmodSync(craft, 0o775)
  fs.chmodSync(dir, 0o775)
  /** @type {string[]} */
  const said = []
  saidStore(dir, undefined, undefined, line => said.push(line)).write('ses_1', ['craft: a'])
  assert.equal(fs.statSync(craft).mode & 0o777, 0o755)
  assert.equal(fs.statSync(dir).mode & 0o777, 0o755)
  assert.deepEqual(saidStore(dir).read('ses_1'), ['craft: a'], 'a restarted plugin reads it')
  assert.equal(said.length, 0, 'healed, nothing is said')
  fs.chmodSync(dir, 0o777)
  assert.deepEqual(saidStore(dir).read('ses_1'), ['craft: a'], 'a read heals it too')
  assert.equal(fs.statSync(dir).mode & 0o777, 0o755)
})

test('a records directory that is a link, or under a ~/.craft that is one, is not healed', () => {
  const root = tmp()
  const elsewhere = path.join(root, 'elsewhere')
  fs.mkdirSync(elsewhere, { mode: 0o700 })
  fs.chmodSync(elsewhere, 0o775)
  fs.mkdirSync(path.join(root, '.craft'), { mode: 0o700 })
  fs.symlinkSync(elsewhere, path.join(root, '.craft', 'said'))
  assert.equal(saidStore(path.join(root, '.craft', 'said')).read('ses_1'), null)
  assert.equal(fs.statSync(elsewhere).mode & 0o777, 0o775)
  const other = tmp()
  const real = path.join(other, 'real')
  fs.mkdirSync(path.join(real, 'said'), { recursive: true, mode: 0o700 })
  fs.chmodSync(real, 0o775)
  fs.chmodSync(path.join(real, 'said'), 0o775)
  fs.symlinkSync(real, path.join(other, '.craft'))
  assert.equal(saidStore(path.join(other, '.craft', 'said')).read('ses_1'), null)
  assert.equal(fs.statSync(real).mode & 0o777, 0o775)
  assert.equal(fs.statSync(path.join(real, 'said')).mode & 0o777, 0o775, 'nor the records directory reached through it')
})

test("only this user's real directory whose sole fault is its write bits for others is healed", () => {
  const dir = { isDirectory: () => true, isSymbolicLink: () => false, mode: 0o40775, uid: 1000 }
  assert.equal(healable(dir, 1000), true)
  assert.equal(healable({ ...dir, mode: 0o40757 }, 1000), true, 'others may write')
  assert.equal(healable({ ...dir, mode: 0o40755 }, 1000), false, 'nothing to heal')
  assert.equal(healable({ ...dir, uid: 1001 }, 1000), false, "another user's")
  assert.equal(healable({ ...dir, isSymbolicLink: () => true }, 1000), false, 'a link')
  assert.equal(healable({ ...dir, isDirectory: () => false }, 1000), false, 'not a directory')
  assert.equal(healable(dir, null), false, 'no uids, nothing to heal')
  const mine = process.getuid?.()
  if (mine !== undefined) assert.equal(healable({ ...dir, uid: mine + 1 }), false, 'by default, the owner is this user')
})

test('a chmod that fails leaves the records in memory, and says so once', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  fs.chmodSync(path.join(root, '.craft'), 0o775)
  /** @type {string[]} */
  const said = []
  const store = saidStore(
    dir,
    undefined,
    undefined,
    line => said.push(line),
    () => {
      throw new Error('EPERM')
    },
  )
  assert.equal(store.read('ses_1'), null)
  store.write('ses_1', ['craft: a'])
  store.read('ses_1')
  assert.deepEqual(files(dir), [])
  assert.equal(said.length, 1)
  assert.equal(fs.statSync(path.join(root, '.craft')).mode & 0o777, 0o775)
})

test('a chmod that returns but changes nothing is judged again, and the records stay in memory', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  fs.chmodSync(dir, 0o775)
  const store = saidStore(
    dir,
    undefined,
    undefined,
    () => undefined,
    () => undefined,
  )
  assert.equal(store.read('ses_1'), null)
  store.write('ses_1', ['craft: a'])
  assert.deepEqual(files(dir), [])
})

test('removing a session judges the directory quietly: the line is kept for a session that lives on', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(path.join(root, '.craft'), { mode: 0o700 })
  fs.mkdirSync(path.join(root, 'elsewhere'), { mode: 0o700 })
  fs.symlinkSync(path.join(root, 'elsewhere'), dir)
  /** @type {string[]} */
  const sessions = []
  const store = saidStore(dir, undefined, undefined, (_line, session) => sessions.push(session))
  store.remove('ses_gone')
  assert.deepEqual(sessions, [])
  store.read('ses_live')
  assert.deepEqual(sessions, ['ses_live'])
})
