import { test, vi } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { run } from './validate-plugin.mjs'

/** A stand-in for the release's layout: a copy with a manifest and one skill, under the directory it is given. */
const lay = (/** @type {string} */ into) => {
  const copy = path.join(into, 'claude-code')
  fs.mkdirSync(path.join(copy, '.claude-plugin'), { recursive: true })
  fs.writeFileSync(path.join(copy, '.claude-plugin', 'plugin.json'), '{}')
  fs.mkdirSync(path.join(copy, 'skills', 'a'), { recursive: true })
  fs.writeFileSync(path.join(copy, 'skills', 'a', 'SKILL.md'), 'body')
  return copy
}

test("the validator reads the laid-out copy's manifest; its exit decides, and the copy is removed", () => {
  /** @type {string[][]} */
  const calls = []
  const seen = { manifest: '', existed: false }
  const exec = (/** @type {string} */ cmd, /** @type {string[]} */ args) => {
    calls.push([cmd, ...args])
    seen.manifest = args[4] ?? ''
    seen.existed = fs.existsSync(path.join(path.dirname(path.dirname(seen.manifest)), 'skills', 'a', 'SKILL.md'))
    return 0
  }
  const ok = run([], {}, { exec, lay })
  assert.equal(ok.exitCode, 0)
  assert.deepEqual(calls[0]?.slice(0, 5), ['npx', '--yes', '@anthropic-ai/claude-code', 'plugin', 'validate'])
  assert.deepEqual(calls[0].slice(6), ['--strict'])
  assert.match(seen.manifest, /claude-code\/\.claude-plugin\/plugin\.json$/)
  assert.ok(seen.existed, 'the validator reads the laid-out copy')
  assert.equal(fs.existsSync(seen.manifest), false, 'the temporary copy is removed')
  const bad = run([], {}, { exec: () => 1, lay })
  assert.equal(bad.exitCode, 1)
  assert.match(bad.stderr.join('\n'), /the validator failed .* \(exit 1\)/)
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
  let manifest = ''
  const exec = (/** @type {string} */ _cmd, /** @type {string[]} */ args) => {
    manifest = args[4] ?? ''
    const copy = path.dirname(path.dirname(manifest))
    assert.equal(path.relative(path.dirname(copy), manifest), path.join('claude-code', '.claude-plugin', 'plugin.json'))
    const delivery = new URL('../claude-code/', import.meta.url)
    assert.equal(fs.readFileSync(manifest, 'utf8'), fs.readFileSync(new URL('.claude-plugin/plugin.json', delivery), 'utf8'), 'plugin manifest')
    assert.equal(fs.readFileSync(path.join(copy, 'hooks/hooks.json'), 'utf8'), fs.readFileSync(new URL('hooks/hooks.json', delivery), 'utf8'), 'hooks payload')
    for (const e of fs.readdirSync(copy, { recursive: true, withFileTypes: true })) if (e.isSymbolicLink()) links.push(e.name)
    assert.ok(fs.existsSync(path.join(copy, 'skills', 'rust-review', 'SKILL.md')), 'the skills reached through the symlink are in the copy')
    return 0
  }
  const r = run([], {}, { exec })
  assert.equal(r.exitCode, 0, r.stderr.join('\n'))
  assert.ok(manifest, 'the validator received the manifest')
  assert.deepEqual(links, [])
})
