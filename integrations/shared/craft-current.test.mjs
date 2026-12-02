// ~/.craft/current, the link to the binary of the highest version run or fetched, that bin/craft and the download
// leave for a person's shell (realm @nick/craft, node #500): the wrapper run against a directory standing in for the
// GitHub release, as craft-wrapper.test.mjs runs it.
import { beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { execFile, execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { promisify } from 'node:util'
import { targetOf } from './craft-bin.mjs'
import { writeExecutable } from './write-executable.mjs'

const ROOT = path.resolve(import.meta.dirname, '../..')
const WRAPPER = path.join(ROOT, 'bin', 'craft')
const SHARED = path.join(ROOT, 'integrations/shared')
const VERSION = JSON.parse(fs.readFileSync(path.join(ROOT, '.release-please-manifest.json'), 'utf8'))['.']
const ASSET = `craft-${targetOf(process.platform, process.arch)}.tar.gz`
const FAKE = '#!/bin/sh\nprintf "%s|" "$@"\n'
const run = promisify(execFile)

let HOME = ''
let RELEASE = ''

beforeEach(() => {
  HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-home-'))
  RELEASE = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-release-'))
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-pack-'))
  fs.writeFileSync(path.join(dir, 'craft'), FAKE, { mode: 0o755 })
  execFileSync('tar', ['-czf', path.join(RELEASE, ASSET), '-C', dir, 'craft'])
  const archive = fs.readFileSync(path.join(RELEASE, ASSET))
  fs.writeFileSync(path.join(RELEASE, `${ASSET}.sha256`), `${createHash('sha256').update(archive).digest('hex')}  ${ASSET}\n`)
  fs.rmSync(dir, { recursive: true, force: true })
})

/** The wrapper run with `args`, its environment `extra` over a clean one. @param {string[]} args @param {Record<string, string>} [extra] */
async function wrapper(args, extra = {}) {
  const env = { PATH: process.env['PATH'] ?? '', HOME, CRAFT_RELEASE_BASE: `file://${RELEASE}`, ...extra }
  return (await run('/bin/sh', [WRAPPER, ...args], { env })).stdout
}

const link = () => path.join(HOME, '.craft', 'current')
/** Where the link points, or null when there is no link. */
const target = () => (fs.lstatSync(link(), { throwIfNoEntry: false })?.isSymbolicLink() ? fs.readlinkSync(link()) : null)
/** A cached binary of `version`. @param {string} version */
function cache(version) {
  const bin = path.join(HOME, '.craft', 'bin', version, 'craft')
  fs.mkdirSync(path.dirname(bin), { recursive: true })
  writeExecutable(bin, FAKE)
}
/** The link pointed at `to` by hand. @param {string} to */
function point(to) {
  fs.mkdirSync(path.dirname(link()), { recursive: true })
  fs.symlinkSync(to, link())
}

test('the first run downloads the binary and links ~/.craft/current to it, relative to ~/.craft; the link runs it', async () => {
  assert.equal(await wrapper(['x']), 'x|')
  assert.equal(target(), `bin/${VERSION}/craft`)
  assert.equal(execFileSync(link(), ['a b'], { encoding: 'utf8' }), 'a b|')
})

test('a binary already in the cache, and --ensure and --ensure --print-path, each leave the link', async () => {
  for (const args of [['x'], ['--ensure'], ['--ensure', '--print-path']]) {
    cache(VERSION)
    fs.rmSync(link(), { force: true })
    await wrapper(args)
    assert.equal(target(), `bin/${VERSION}/craft`, args.join(' '))
  }
})

test('a link to a higher cached version stays; one to a lower version, or to a binary that is gone, moves to this one', async () => {
  cache(VERSION)
  cache('999.0.0')
  point('bin/999.0.0/craft')
  await wrapper(['x'])
  assert.equal(target(), 'bin/999.0.0/craft')
  for (const to of ['bin/0.1.0/craft', 'bin/998.0.0/craft']) {
    if (to.startsWith('bin/0.1')) cache('0.1.0')
    fs.rmSync(link())
    point(to)
    await wrapper(['x'])
    assert.equal(target(), `bin/${VERSION}/craft`, to)
  }
})

test("a person's own link elsewhere or a file in its place is left as it is", async () => {
  cache(VERSION)
  const own = path.join(HOME, 'my-build')
  writeExecutable(own, FAKE)
  point(own)
  await wrapper(['x'])
  assert.equal(target(), own)
  fs.rmSync(link())
  fs.writeFileSync(link(), 'mine\n')
  await wrapper(['x'])
  assert.equal(fs.readFileSync(link(), 'utf8'), 'mine\n')
})

test('a local build (CRAFT_BIN) leaves no link', async () => {
  const local = path.join(HOME, 'local')
  writeExecutable(local, FAKE)
  await wrapper(['x'], { CRAFT_BIN: local })
  await wrapper(['--ensure', '--print-path'], { CRAFT_BIN: local })
  assert.equal(fs.existsSync(path.join(HOME, '.craft')), false)
})

test('a Windows target leaves no link, even where the name craft finds craft.exe, as Cygwin and MSYS do', () => {
  const dir = path.join(HOME, '.craft', 'bin', VERSION)
  fs.mkdirSync(dir, { recursive: true })
  for (const name of ['craft.exe', 'craft']) writeExecutable(path.join(dir, name), FAKE)
  const env = { PATH: process.env['PATH'] ?? '', HOME, CRAFT_TARGET: 'x86_64-pc-windows-msvc' }
  execFileSync('sh', ['-c', '. ./craft-fetch.sh; craft_current "$1"', 'sh', VERSION], { cwd: SHARED, env })
  assert.equal(target(), null)
})

test('versions compare by number, not by text', () => {
  /** @param {string} a @param {string} b */
  const above = (a, b) => {
    try {
      execFileSync('sh', ['-c', '. ./craft-fetch.sh; _cf_above "$1" "$2"', 'sh', a, b], { cwd: SHARED })
      return true
    } catch {
      return false
    }
  }
  assert.equal(above('0.10.0', '0.9.0'), true)
  assert.equal(above('0.9.0', '0.10.0'), false)
  assert.equal(above('1.0.0', '0.99.99'), true)
  assert.equal(above('0.61.0', '0.61.0'), false)
  assert.equal(above('0.61.1', '0.61.0'), true)
  assert.equal(above('0.62.0', 'local'), false, 'a version that is no number is never below')
})
