// The shipped Node entries feed knip's production run and dependency-cruiser's reach rule: an entry
// that names no file, or a list that lost one, would quietly narrow what both configs hold.
import { onTestFinished, test } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { SHIPPED_NODE_ENTRIES } from './shipped-entries.mjs'
import { layOut } from './laid-out.mjs'

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')

test('the shipped entries are the run-record CLI, the SessionStart hook, the reviewer-dispatch hook, the engine source-map reader stub, the craft binary fetcher, the run-record adapter that binary runs, the pi extension, the OpenCode plugin and its TUI footer entry, each a real file', () => {
  assert.deepEqual([...SHIPPED_NODE_ENTRIES].sort(), [
    'integrations/opencode/plugin/index.ts',
    'integrations/opencode/plugin/tui/tui.mjs',
    'integrations/pi/pi-extension.mjs',
    'integrations/shared/craft-bin.mjs',
    'integrations/shared/craft-log-run.mjs',
    'integrations/shared/engine-source-map.mjs',
  ])
  for (const entry of SHIPPED_NODE_ENTRIES) assert.ok(fs.statSync(path.join(root, entry)).isFile(), entry)
})

test('the old engine source-map command in the OpenCode package fails with its replacement command', () => {
  const into = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-shipped-entries-'))
  onTestFinished(() => fs.rmSync(into, { recursive: true, force: true }))
  const cwd = layOut('opencode', into)
  const result = spawnSync(process.execPath, ['integrations/shared/engine-source-map.mjs', 'review', 'workflow.js:10:2'], { cwd, encoding: 'utf8' })
  assert.equal(result.status, 1, result.stderr)
  assert.ok(result.stderr.includes('sh "<plugin root>/integrations/shared/craft-cli.sh" engine-map <engine> workflow.js:<line>:<column>'), result.stderr)
})
