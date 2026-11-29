import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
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

test('a layout that fails fails with one line, and the validator never runs', () => {
  const r = run(
    [],
    {},
    {
      exec: () => assert.fail('no validator without a copy'),
      lay: () => {
        throw new Error('cargo xtask materialize-claude-code --lay: no such file')
      },
    },
  )
  assert.equal(r.exitCode, 1)
  assert.match(r.stderr.join('\n'), /^validate-plugin: cargo xtask materialize-claude-code --lay: /)
})

test("the default layout is the release's own: the checkout's delivery with no symlink left", () => {
  /** @type {string[]} */
  const links = []
  const exec = (/** @type {string} */ _cmd, /** @type {string[]} */ args) => {
    const copy = path.dirname(path.dirname(args[4] ?? ''))
    for (const e of fs.readdirSync(copy, { recursive: true, withFileTypes: true })) if (e.isSymbolicLink()) links.push(e.name)
    assert.ok(fs.existsSync(path.join(copy, 'skills', 'rust-review', 'SKILL.md')), 'the skills reached through the symlink are in the copy')
    return 0
  }
  assert.equal(run([], {}, { exec }).exitCode, 0)
  assert.deepEqual(links, [])
})
