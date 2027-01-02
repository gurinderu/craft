import { test, vi } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { ROOT } from './repo-root.mjs'
import { run } from './validate-plugin.mjs'

/** A stand-in for the layout: a copy with a manifest and one skill, under the directory it is given, named by its plugin. */
const lay = (/** @type {string} */ into, /** @type {string | undefined} */ plugin) => {
  const copy = path.join(into, plugin ?? 'claude-code')
  fs.mkdirSync(path.join(copy, '.claude-plugin'), { recursive: true })
  fs.writeFileSync(path.join(copy, '.claude-plugin', 'plugin.json'), '{}')
  fs.mkdirSync(path.join(copy, 'skills', 'a'), { recursive: true })
  fs.writeFileSync(path.join(copy, 'skills', 'a', 'SKILL.md'), 'body')
  return copy
}

/** The left-behind `craft`, validated where it lies. */
const MOVED = path.join(ROOT, 'integrations', 'moved', 'claude-code')

/** The tree a validator call reads: the directory its manifest argument is under. */
const treeOf = (/** @type {string[]} */ args) => path.dirname(path.dirname(args[4] ?? ''))

test("the validator reads each laid-out copy's manifest: the whole delivery and the two plugins, then the left-behind one in place; the copies are removed", () => {
  /** @type {string[][]} */
  const calls = []
  const exec = (/** @type {string} */ cmd, /** @type {string[]} */ args) => {
    calls.push([cmd, ...args])
    assert.ok(fs.existsSync(args[4] ?? ''), 'the validator reads a tree that is there')
    return 0
  }
  assert.equal(run([], {}, { exec, lay }).exitCode, 0)
  const read = calls.map(([, ...args]) => treeOf(args))
  assert.equal(read.pop(), MOVED)
  assert.deepEqual(
    read.map(tree => path.basename(tree)),
    ['claude-code', 'review', 'developer'],
  )
  for (const call of calls) {
    assert.deepEqual(call.slice(0, 5), ['npx', '--yes', '@anthropic-ai/claude-code', 'plugin', 'validate'])
    assert.deepEqual(call.slice(6), ['--strict'])
    assert.match(call[5] ?? '', /\/\.claude-plugin\/plugin\.json$/)
  }
  for (const tree of read) assert.equal(fs.existsSync(tree), false, 'the temporary copy is removed')
})

test('a refusal of any one tree fails the run and names that tree', () => {
  for (const [bad, what] of [
    ['claude-code', 'the materialized integrations/claude-code'],
    ['review', 'the materialized integrations/claude-code (--plugin review)'],
    ['developer', 'the materialized integrations/claude-code (--plugin developer)'],
    [MOVED, 'integrations/moved/claude-code'],
  ]) {
    const named = (/** @type {string} */ tree) => (tree === MOVED ? MOVED : path.basename(tree))
    const exec = (/** @type {string} */ _cmd, /** @type {string[]} */ args) => (named(treeOf(args)) === bad ? 1 : 0)
    const r = run([], {}, { exec, lay })
    assert.equal(r.exitCode, 1, bad)
    assert.deepEqual(r.stderr, [`validate-plugin: the validator failed on ${what} (exit 1)`])
  }
})

test('a failed layout reports Cargo stderr at the command line and never starts the validator', t => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'validate-plugin-test-'))
  t.onTestFinished(() => fs.rmSync(dir, { recursive: true, force: true }))
  fs.writeFileSync(path.join(dir, 'cargo'), '#!/bin/sh\necho "fixture: cannot lay out hooks" >&2\nexit 23\n', { mode: 0o755 })
  fs.writeFileSync(path.join(dir, 'npx'), '#!/bin/sh\n: > "$TMPDIR/validator-ran"\n', { mode: 0o755 })
  const script = fileURLToPath(new URL('./validate-plugin.mjs', import.meta.url))
  const r = spawnSync(process.execPath, [script], { cwd: dir, env: { PATH: dir, TMPDIR: dir }, encoding: 'utf8' })
  assert.ifError(r.error)
  assert.equal(r.status, 1)
  assert.equal(r.stderr, 'validate-plugin: cargo xtask materialize-claude-code --lay: fixture: cannot lay out hooks\n')
  assert.equal(fs.existsSync(path.join(dir, 'validator-ran')), false, 'npx must not run after a failed layout')
})

test("the default layout is the release's own: the checkout's delivery with no symlink left", t => {
  vi.stubEnv('CARGO_NET_OFFLINE', 'true')
  t.onTestFinished(() => {
    vi.unstubAllEnvs()
  })
  /** @type {string[]} */
  const links = []
  /** @type {string[]} */
  const trees = []
  const exec = (/** @type {string} */ _cmd, /** @type {string[]} */ args) => {
    const manifest = args[4] ?? ''
    const copy = treeOf(args)
    if (copy === MOVED) return 0
    trees.push(path.basename(copy))
    for (const e of fs.readdirSync(copy, { recursive: true, withFileTypes: true })) if (e.isSymbolicLink()) links.push(e.name)
    if (trees.length > 1) return 0
    assert.equal(path.relative(path.dirname(copy), manifest), path.join('claude-code', '.claude-plugin', 'plugin.json'))
    const delivery = new URL('../claude-code/', import.meta.url)
    assert.equal(fs.readFileSync(manifest, 'utf8'), fs.readFileSync(new URL('.claude-plugin/plugin.json', delivery), 'utf8'), 'plugin manifest')
    assert.equal(fs.readFileSync(path.join(copy, 'hooks/hooks.json'), 'utf8'), fs.readFileSync(new URL('hooks/hooks.json', delivery), 'utf8'), 'hooks payload')
    assert.ok(fs.existsSync(path.join(copy, 'skills', 'rust-review', 'SKILL.md')), 'the skills reached through the symlink are in the copy')
    return 0
  }
  const r = run([], {}, { exec })
  assert.equal(r.exitCode, 0, r.stderr.join('\n'))
  assert.deepEqual(trees, ['claude-code', 'craft-review', 'craft-developer'], "the tool laid out each plugin's tree")
  assert.deepEqual(links, [])
})
