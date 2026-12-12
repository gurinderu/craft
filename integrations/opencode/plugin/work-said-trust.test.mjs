// The way to the 2.x work hook's records, judged before every use (work-said-dir.ts, work-said-disk.ts): what is left
// alone stays untouched by every use, what is judged is judged each time, and a heal or a read goes through the
// descriptor it judged.
import { afterEach, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { syncBuiltinESMExports } from 'node:module'
import os from 'node:os'
import path from 'node:path'
import { saidStore } from './work-said-disk.ts'
import { trustedHome } from './work-said-dir.ts'

/** @type {string[]} */
const made = []
afterEach(() => {
  for (const dir of made.splice(0)) {
    fs.chmodSync(dir, 0o700)
    fs.rmSync(dir, { recursive: true, force: true })
  }
  vi.restoreAllMocks()
})
const tmp = () => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-trust-')))
  made.push(dir)
  return dir
}
/** Every file under `dir`, relative to it. @param {string} dir */
const files = dir => (fs.existsSync(dir) ? fs.readdirSync(dir, { recursive: true, encoding: 'utf8' }).sort() : [])
const DAY = 24 * 60 * 60 * 1000
/** A chmod the platform refuses, as it would for a directory not this user's. */
const refused = () => {
  throw new Error('EPERM')
}
/** A chmod that only counts its calls. */
const counting = () => {
  /** @type {number[]} */
  const calls = []
  return { calls, chmod: (/** @type {number} */ _fd, /** @type {number} */ mode) => void calls.push(mode) }
}
/** Sets a file's times to `ms`. @param {string} file @param {number} ms */
const at = (file, ms) => fs.utimesSync(file, ms / 1000, ms / 1000)

/** Runs `act` with `fs[name]` wrapped by `wrap`, the module's named import seeing it too. */
function spying(/** @type {'openSync'} */ name, /** @type {(real: any) => any} */ wrap, /** @type {() => void} */ act) {
  const real = fs[name]
  fs[name] = wrap(real)
  syncBuiltinESMExports()
  try {
    act()
  } finally {
    fs[name] = real
    syncBuiltinESMExports()
  }
}

test('a records directory left alone is never pruned, however old the records in it', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  saidStore(dir).write('ses_old', ['craft: a'])
  at(path.join(dir, 'ses_old'), Date.now() - 3 * DAY)
  fs.chmodSync(dir, 0o770)
  const later = Date.now()
  const store = saidStore(
    dir,
    () => later,
    () => later,
    () => undefined,
    refused,
  )
  store.write('ses_new', ['craft: b'])
  assert.deepEqual(files(dir), ['ses_old'], 'nothing pruned, nothing written')
  fs.chmodSync(dir, 0o700)
  saidStore(
    dir,
    () => later,
    () => later,
  ).write('ses_new', ['craft: b'])
  assert.deepEqual(files(dir), ['ses_new'], 'trusted, the same write prunes it')
})

test('a first write with no records directory under a ~/.craft that is a link writes no record and says so once', () => {
  const root = tmp()
  const elsewhere = path.join(root, 'elsewhere')
  fs.mkdirSync(elsewhere, { mode: 0o700 })
  fs.symlinkSync(elsewhere, path.join(root, '.craft'))
  /** @type {string[]} */
  const said = []
  const store = saidStore(path.join(root, '.craft', 'said'), undefined, undefined, line => said.push(line))
  store.write('ses_1', ['craft: a'])
  store.write('ses_1', ['craft: a', 'craft: b'])
  // The records directory itself is made before the way is judged (an accepted Low of #290's change); no record is.
  assert.deepEqual(
    files(elsewhere).filter(f => f !== 'said'),
    [],
    'no record where the link points',
  )
  assert.deepEqual(store.read('ses_1'), null)
  assert.equal(said.length, 1)
})

test('a records directory reached through a parent that is a link is neither touched nor removed through', () => {
  const root = tmp()
  const real = path.join(root, 'real')
  saidStore(path.join(real, 'said')).write('ses_1', ['craft: a'])
  const record = path.join(real, 'said', 'ses_1')
  const old = Date.now() - 2 * DAY
  at(record, old)
  fs.symlinkSync(real, path.join(root, 'craft'))
  const store = saidStore(path.join(root, 'craft', 'said'))
  assert.equal(store.touch('ses_1'), false)
  assert.equal(Math.round(fs.statSync(record).mtimeMs / 1000), Math.round(old / 1000), 'the record keeps its time')
  store.remove('ses_1')
  assert.equal(fs.readFileSync(record, 'utf8'), 'craft: a\n', 'and is not removed')
})

test('under a parent others may write that cannot be made private, an existing record is left as it was', () => {
  const root = tmp()
  const parent = path.join(root, 'craft')
  const dir = path.join(parent, 'said')
  saidStore(dir).write('ses_1', ['craft: a'])
  fs.chmodSync(parent, 0o770)
  const store = saidStore(dir, undefined, undefined, () => undefined, refused)
  store.write('ses_1', ['craft: planted'])
  assert.equal(fs.readFileSync(path.join(dir, 'ses_1'), 'utf8'), 'craft: a\n')
})

test('a home others may write is refused, though it is root’s or this user’s', () => {
  const home = { isDirectory: () => true, mode: 0o40750, uid: 1000 }
  assert.equal(trustedHome({ ...home, mode: 0o40752 }, 1000), false, 'others may write it')
  assert.equal(trustedHome({ ...home, uid: 0, mode: 0o40777 }, 1000), false, "root's, and anyone may write it")
  assert.equal(trustedHome({ ...home, uid: 0, mode: 0o40770 }, 1000), false, "root's, and its group may write it")
})

test('a records directory not made yet is silence: nothing said, nothing read, nothing made by a read', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  /** @type {string[]} */
  const said = []
  const store = saidStore(dir, undefined, undefined, line => said.push(line))
  assert.deepEqual(store.read('ses_1'), [])
  assert.equal(store.touch('ses_1'), false)
  store.remove('ses_1')
  assert.deepEqual(said, [])
  assert.deepEqual(files(root), [])
})

test('a directory that turns untrusted mid-session is judged again at its next use, and said once', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  /** @type {string[]} */
  const said = []
  const store = saidStore(dir, undefined, undefined, line => said.push(line), refused)
  store.write('ses_1', ['craft: a'])
  assert.deepEqual(store.read('ses_1'), ['craft: a'])
  fs.chmodSync(dir, 0o770)
  assert.equal(store.read('ses_1'), null)
  store.write('ses_1', ['craft: a', 'craft: b'])
  assert.equal(store.touch('ses_1'), false)
  assert.equal(fs.readFileSync(path.join(dir, 'ses_1'), 'utf8'), 'craft: a\n')
  assert.equal(said.length, 1)
  fs.chmodSync(dir, 0o700)
  assert.deepEqual(store.read('ses_1'), ['craft: a'], 'trusted again, it is read again')
})

test('by default the line about a directory left alone goes to stderr, once', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(path.join(root, '.craft'), { mode: 0o700 })
  fs.mkdirSync(path.join(root, 'elsewhere'), { mode: 0o700 })
  fs.symlinkSync(path.join(root, 'elsewhere'), dir)
  const err = vi.spyOn(console, 'error').mockImplementation(() => undefined)
  const store = saidStore(dir)
  store.read('ses_1')
  store.write('ses_1', ['craft: a'])
  assert.equal(err.mock.calls.length, 1)
  assert.match(String(err.mock.calls[0]?.[0]), /^craft: tell the user: /)
  assert.ok(String(err.mock.calls[0]?.[0]).includes(dir))
})

test('no directory that cannot be healed is ever chmodded: a link, one reached through a link, or one under an untrusted home', () => {
  const linked = tmp()
  fs.mkdirSync(path.join(linked, '.craft'), { mode: 0o700 })
  fs.mkdirSync(path.join(linked, 'elsewhere'), { mode: 0o700 })
  fs.chmodSync(path.join(linked, 'elsewhere'), 0o775)
  fs.symlinkSync(path.join(linked, 'elsewhere'), path.join(linked, '.craft', 'said'))
  const through = tmp()
  fs.mkdirSync(path.join(through, 'real', 'said'), { recursive: true, mode: 0o700 })
  fs.chmodSync(path.join(through, 'real'), 0o775)
  fs.chmodSync(path.join(through, 'real', 'said'), 0o775)
  fs.symlinkSync(path.join(through, 'real'), path.join(through, '.craft'))
  const home = tmp()
  fs.mkdirSync(path.join(home, '.craft', 'said'), { recursive: true, mode: 0o700 })
  fs.chmodSync(path.join(home, '.craft'), 0o775)
  fs.chmodSync(path.join(home, '.craft', 'said'), 0o775)
  fs.chmodSync(home, 0o770)
  for (const root of [linked, through, home]) {
    const { calls, chmod } = counting()
    const store = saidStore(path.join(root, '.craft', 'said'), undefined, undefined, () => undefined, chmod)
    assert.equal(store.read('ses_1'), null, root)
    store.write('ses_1', ['craft: a'])
    assert.equal(store.touch('ses_1'), false)
    assert.deepEqual(calls, [], `nothing chmodded under ${root}`)
  }
})

test('a directory swapped for a link between its judgement and its heal is not healed through the link', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  fs.chmodSync(dir, 0o775)
  const target = path.join(root, 'target')
  fs.mkdirSync(target, { mode: 0o700 })
  fs.chmodSync(target, 0o775)
  const { calls, chmod } = counting()
  let swapped = false
  spying(
    'openSync',
    real =>
      (/** @type {any[]} */ ...args) => {
        if (!swapped && args[0] === dir) {
          swapped = true
          fs.rmdirSync(dir)
          fs.symlinkSync(target, dir)
        }
        return real(...args)
      },
    () => {
      assert.equal(saidStore(dir, undefined, undefined, () => undefined, chmod).read('ses_1'), null)
    },
  )
  assert.equal(swapped, true, 'the heal opened the directory')
  assert.deepEqual(calls, [], 'nothing was chmodded through the link')
  assert.equal(fs.statSync(target).mode & 0o777, 0o775)
})

test('a record is read through the descriptor it was judged by, not its path again', () => {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  saidStore(dir).write('ses_1', ['craft: a'])
  const planted = path.join(root, 'planted')
  fs.writeFileSync(planted, 'craft: planted\n', { mode: 0o600 })
  const file = path.join(dir, 'ses_1')
  /** @type {string[] | null} */
  let got = null
  spying(
    'openSync',
    real =>
      (/** @type {any[]} */ ...args) => {
        const fd = real(...args)
        if (args[0] === file) fs.renameSync(planted, file)
        return fd
      },
    () => {
      got = saidStore(dir).read('ses_1')
    },
  )
  assert.deepEqual(got, ['craft: a'])
  assert.equal(fs.readFileSync(file, 'utf8'), 'craft: planted\n', 'the path names the planted file by then')
})

/**
 * The said directory under a private ~/.craft, made 0775; a store over it whose chmod records each mode it was asked
 * for and the directory (by inode) the descriptor names, and whose open of that directory first runs `swap` — `'before'`
 * the real open or `'after'` it; the swap moves the directory aside and makes a private one holding a record of `ses_1`.
 * What the swap moved aside, what the path names then, the calls, what the read of `ses_1` gave and what was said.
 * @param {'before' | 'after'} when
 */
function healedAcrossASwap(when) {
  const root = tmp()
  const dir = path.join(root, '.craft', 'said')
  fs.mkdirSync(dir, { recursive: true, mode: 0o700 })
  fs.chmodSync(dir, 0o775)
  /** @type {{ mode: number, ino: number }[]} */
  const calls = []
  const chmod = (/** @type {number} */ fd, /** @type {number} */ mode) => void calls.push({ mode, ino: fs.fstatSync(fd).ino })
  /** @type {unknown} */
  let failed
  let swapped = false
  /** @type {string[]} */
  const said = []
  /** @type {string[] | null | undefined} */
  let read
  const swap = () => {
    swapped = true
    try {
      fs.renameSync(dir, `${dir}.aside`)
      fs.mkdirSync(dir, { mode: 0o700 })
      fs.writeFileSync(path.join(dir, 'ses_1'), 'craft: swapped in\n', { mode: 0o600 })
    } catch (e) {
      failed = e
    }
  }
  spying(
    'openSync',
    real =>
      (/** @type {any[]} */ ...args) => {
        const ours = !swapped && args[0] === dir
        if (ours && when === 'before') swap()
        const fd = real(...args)
        if (ours && when === 'after') swap()
        return fd
      },
    () => {
      read = saidStore(dir, undefined, undefined, line => said.push(line), chmod).read('ses_1')
    },
  )
  assert.equal(failed, undefined, 'the swap itself went through')
  assert.equal(swapped, true, 'the heal opened the directory')
  const mode = (/** @type {string} */ d) => fs.statSync(d).mode & 0o777
  return {
    aside: fs.statSync(`${dir}.aside`).ino,
    now: fs.statSync(dir).ino,
    calls,
    read,
    said,
    modes: { aside: mode(`${dir}.aside`), now: mode(dir) },
  }
}

test('the heal judges and changes the directory it opened, not what the path names after the open', () => {
  const { aside, now, calls, read, said } = healedAcrossASwap('after')
  assert.notEqual(aside, now)
  assert.deepEqual(calls, [{ mode: 0o755, ino: aside }], 'the opened directory, others able to write it, is the one healed')
  // Healed, the directory is trusted and the record read by its path, which names the private directory swapped in
  // by then: the record itself is judged again by the descriptor it is read through (owner, mode, no link), so what it
  // gives is that directory's record, not left alone (`null`) nor taken for one not made yet (`[]`).
  assert.deepEqual(read, ['craft: swapped in'], 'the record at the path, judged by its own descriptor')
  assert.deepEqual(said, [], 'nothing said')
})

test('the heal judges the directory it opened, not what the path named before the open', () => {
  const { calls, read, said, modes } = healedAcrossASwap('before')
  assert.deepEqual(calls, [], 'the directory opened is already private: nothing to heal, whatever the path held before')
  // Nothing to heal, not a heal that threw: the directory is trusted and its record read — not left alone (`null`) nor
  // taken for one not made yet (`[]`) — and nothing is said.
  assert.deepEqual(read, ['craft: swapped in'], 'the private directory it opened is trusted, its record read')
  assert.deepEqual(said, [], 'no word that the records are kept in memory only')
  assert.deepEqual(modes, { aside: 0o775, now: 0o700 }, 'neither directory changed')
})
