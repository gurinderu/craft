import { afterEach, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { realOrResolved, runIfMain } from './script-main.mjs'

const SCRIPT = path.resolve('integrations/shared', 'some-script.mjs')
const argv = process.argv
const exitCode = process.exitCode

afterEach(() => {
  process.argv = argv
  process.exitCode = exitCode
  vi.restoreAllMocks()
})

test('runIfMain: an imported module is not run', async () => {
  let called = false
  const ran = await runIfMain(pathToFileURL(SCRIPT).href, () => {
    called = true
    return Promise.resolve({ exitCode: 1, stdout: [], stderr: [] })
  })
  assert.equal(ran, false)
  assert.equal(called, false)
})

test('runIfMain: no script path (node -e, a REPL) is not run', async () => {
  process.argv = [argv[0] ?? 'node']
  assert.equal(await runIfMain(pathToFileURL(SCRIPT).href, () => Promise.reject(new Error('ran'))), false)
})

test('runIfMain: the script Node was given runs on the arguments after it, prints its lines, sets the exit code', async () => {
  process.argv = [argv[0] ?? 'node', path.relative(process.cwd(), SCRIPT), '--base', 'x']
  const out = vi.spyOn(console, 'log').mockImplementation(() => undefined)
  const err = vi.spyOn(console, 'error').mockImplementation(() => undefined)
  /** @type {unknown[]} */
  const seen = []
  const ran = await runIfMain(pathToFileURL(SCRIPT).href, (a, env) => {
    seen.push(a, env)
    return Promise.resolve({ exitCode: 3, stdout: ['o1', 'o2'], stderr: ['e1'] })
  })
  const code = process.exitCode
  process.exitCode = exitCode
  assert.equal(ran, true)
  assert.deepEqual(seen, [['--base', 'x'], process.env])
  assert.deepEqual(out.mock.calls, [['o1'], ['o2']])
  assert.deepEqual(err.mock.calls, [['e1']])
  assert.equal(code, 3)
})

/**
 * A script launched through runIfMain, in a directory of its own: its run exits 1, saying its arguments on stderr.
 * @param {string} dir @returns {string} the script's path
 */
function launched(dir) {
  const script = path.join(dir, 'launched.mjs')
  const main = pathToFileURL(path.resolve('integrations/shared', 'script-main.mjs')).href
  fs.writeFileSync(
    script,
    `import { runIfMain } from ${JSON.stringify(main)}\nawait runIfMain(import.meta.url, argv => ({ exitCode: 1, stdout: [], stderr: ['FAIL ' + argv.join(' ')] }))\n`,
  )
  return script
}

test("runIfMain: from the command line, a script exits with its run's code", t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-script-main-'))
  t.onTestFinished(() => fs.rmSync(dir, { recursive: true, force: true }))
  const r = spawnSync(process.execPath, [launched(dir), '--base', 'no-such-ref'], { encoding: 'utf8' })
  assert.equal(r.status, 1)
  assert.match(r.stderr, /^FAIL --base no-such-ref$/m)
  assert.equal(r.stdout, '')
})

test('runIfMain: a script path that does not exist is not run, and does not throw', async () => {
  process.argv = [argv[0] ?? 'node', path.resolve('integrations/shared', 'no-such-dir', 'x.mjs')]
  assert.equal(await runIfMain(pathToFileURL(SCRIPT).href, () => Promise.reject(new Error('ran'))), false)
})

test('runIfMain: a script reached through a symlinked directory still runs and exits with its code', t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-script-main-'))
  t.onTestFinished(() => fs.rmSync(dir, { recursive: true, force: true }))
  const real = path.join(dir, 'real')
  fs.mkdirSync(real)
  const script = launched(real)
  const link = path.join(dir, 'checkout')
  fs.symlinkSync(real, link, 'dir')
  const r = spawnSync(process.execPath, [path.join(link, path.basename(script)), '--base', 'no-such-ref'], { encoding: 'utf8' })
  assert.equal(r.status, 1)
  assert.equal(r.stdout, '')
  assert.notEqual(r.stderr, '')
})

test('realOrResolved: a path that cannot be resolved to a real file is resolved as written', () => {
  assert.equal(realOrResolved('/nonexistent-craft/../nonexistent-craft/x.mjs'), path.resolve('/nonexistent-craft/x.mjs'))
  const here = path.dirname(new URL(import.meta.url).pathname)
  assert.equal(realOrResolved(here), fs.realpathSync(here))
})

// A throw the script does not catch must not take the lines it already said with it: they are written as
// they arise. A copy of the checker whose plugin manifest is unreadable throws after its parse lines.
test('runIfMain: lines a script said before an uncaught throw still reach the stream', t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-script-throw-'))
  t.onTestFinished(() => fs.rmSync(dir, { recursive: true, force: true }))
  for (const sub of ['integrations/shared', 'integrations/claude-code/workflows', 'integrations/claude-code/.claude-plugin'])
    fs.mkdirSync(path.join(dir, sub), { recursive: true })
  for (const f of fs.readdirSync('integrations/shared').filter(f => f.endsWith('.mjs') && !f.endsWith('.test.mjs')))
    fs.copyFileSync(path.join('integrations/shared', f), path.join(dir, 'integrations/shared', f))
  fs.writeFileSync(path.join(dir, 'integrations', 'claude-code', 'workflows', 'a.js'), 'export const meta = {}\n')
  fs.writeFileSync(path.join(dir, 'integrations', 'claude-code', '.claude-plugin', 'plugin.json'), '{')
  const r = spawnSync(process.execPath, [path.join(dir, 'integrations/shared', 'check-workflows.mjs')], { encoding: 'utf8' })
  assert.notEqual(r.status, 0)
  assert.match(r.stdout, /^ok {4}a\.js$/m)
  assert.match(r.stderr, /SyntaxError|JSON/)
})
