// The plugin left behind under the name `craft` on Codex (realm @nick/craft, #1112): a manifest and one skill whose name,
// which Codex lists before any trust step, says where the review went. install-pin.test.mjs holds the tag in its text.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { ROOT } from './repo-root.mjs'

const MOVED = 'integrations/moved/codex'
/** @param {string} file */
const read = file => fs.readFileSync(path.join(ROOT, file), 'utf8')
const manifest = JSON.parse(read(`${MOVED}/.codex-plugin/plugin.json`))
const NAME = 'review-moved-to-craft-review'

test('the manifest is `craft` at the version of the whole delivery, moved by release-please, with no hooks to trust', () => {
  assert.equal(manifest.name, 'craft')
  assert.equal(manifest.version, JSON.parse(read('.codex-plugin/plugin.json')).version)
  assert.equal('hooks' in manifest, false)
  /** @type {{ path: string }[]} */
  const extra = JSON.parse(read('release-please-config.json')).packages['.']['extra-files']
  assert.deepEqual(
    extra.filter(f => f.path === `${MOVED}/.codex-plugin/plugin.json`),
    [{ type: 'json', path: `${MOVED}/.codex-plugin/plugin.json`, jsonpath: '$.version' }],
  )
})

test('its one skill, in the directory the manifest names, is called what its directory is', () => {
  assert.equal(manifest.skills, './skills/')
  assert.deepEqual(fs.readdirSync(path.join(ROOT, MOVED, 'skills')), [NAME])
  assert.equal(/^---\nname: (.+)\n/.exec(read(`${MOVED}/skills/${NAME}/SKILL.md`))?.[1], NAME)
})

test('the text gives both install commands, and the one that removes the notice apart: pasted together, it would run after a failed install', () => {
  const blocks = [...read(`${MOVED}/skills/${NAME}/SKILL.md`).matchAll(/^```sh\n([^`]*)^```$/gm)].map(m => m[1])
  assert.deepEqual(blocks.slice(0, 2), ['codex plugin add craft-review@craft\ncodex plugin add craft-developer@craft\n', 'codex plugin remove craft@craft\n'])
})
