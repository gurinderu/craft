// The developer package's entry (developer.ts), run from the tree `cargo xtask materialize-opencode --plugin developer`
// lays, against a context that refuses every surface but the skill editor.
import { onTestFinished, test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { layOut } from '../../shared/laid-out.mjs'
import { ROOT } from '../../shared/repo-root.mjs'
import craft from './index.ts'

/** The laid tree, its links resolved as the entry resolves its own place, and the plugin its package.json exports. */
async function laid() {
  const dir = fs.mkdtempSync(path.join(fs.realpathSync(os.tmpdir()), 'craft-developer-'))
  onTestFinished(() => fs.rmSync(dir, { recursive: true, force: true }))
  const tree = layOut('opencode', dir, 'developer')
  const { exports } = JSON.parse(fs.readFileSync(path.join(tree, 'package.json'), 'utf8'))
  assert.deepEqual(Object.keys(exports), ['./server'], 'no TUI plugin, no RPC')
  const { default: plugin } = await import(pathToFileURL(path.join(tree, exports['./server'])).href)
  return { tree, plugin }
}

/** An object that has `parts` alone: anything else asked of it fails the test. @param {string} name @param {Record<string, unknown>} parts */
const only = (name, parts) =>
  new Proxy(parts, {
    get: (all, key) => (typeof key === 'string' && key in all ? all[key] : assert.fail(`the entry asked for ${name}.${String(key)}`)),
  })

test('the developer entry registers exactly the skills laid beside it and touches nothing else', async () => {
  const { tree, plugin } = await laid()
  assert.deepEqual(Object.keys(plugin).sort(), ['id', 'setup'])
  assert.equal(plugin.id, 'craft-developer')
  assert.notEqual(plugin.id, craft.id, 'both plugins load side by side')
  /** @type {any[]} */
  const added = []
  let disposed = 0
  const skill = only('ctx.skill', {
    transform: (/** @type {(editor: unknown) => void} */ edit) => {
      edit(only('the skill editor', { add: (/** @type {unknown} */ s) => added.push(s) }))
      return Promise.resolve({
        dispose: () => {
          disposed++
          return Promise.resolve()
        },
      })
    },
  })
  const dispose = await plugin.setup(only('ctx', { skill }))
  const marks = JSON.parse(fs.readFileSync(path.join(ROOT, 'skills/deliveries.json'), 'utf8'))
  assert.deepEqual(
    added.map(s => s.id),
    [...marks.developer, ...marks.both].sort(),
  )
  for (const s of added) {
    assert.equal(s.path, path.join(tree, 'skills', s.id, 'SKILL.md'))
    const text = fs.readFileSync(path.join(ROOT, 'skills', s.id, 'SKILL.md'), 'utf8')
    assert.equal(s.name, s.id)
    assert.ok(s.description.length > 0, s.id)
    assert.ok(s.content.length > 0 && text.trimEnd().endsWith(s.content), s.id)
  }
  assert.equal(disposed, 0)
  await dispose()
  assert.equal(disposed, 1)
})

test('a host that refuses the registration fails the setup, which OpenCode reports as a failed plugin', async () => {
  const { plugin } = await laid()
  const refusing = only('ctx', { skill: only('ctx.skill', { transform: () => Promise.reject(new Error('no such editor')) }) })
  await assert.rejects(plugin.setup(refusing), /no such editor/)
})
