// The one-release stubs of the retired Rust audit (integrations/shared/retired-rust-audit.mjs): the Claude Code
// `craft:rust-audit` workflow runs nothing and names `craft:audit`; the OpenCode `/rust-audit` command names `/audit`.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { runEngine } from './engine-harness.mjs'

const ROOT = join(import.meta.dirname, '../..')

test('the retired rust-audit workflow runs nothing and names craft:audit', async () => {
  const run = await runEngine('rust-audit', { script: {} })
  assert.deepEqual(run.calls, [])
  assert.match(run.report, /retired/)
  assert.match(run.report, /Launch `craft:audit` instead/)
  assert.match(run.report, /nothing ran, no record was filed/)
})

test('the retired /rust-audit command names /audit and calls no tool', () => {
  const text = readFileSync(join(ROOT, 'integrations/opencode/commands/rust-audit.md'), 'utf8')
  assert.match(text, /retired/)
  assert.match(text, /`\/audit`/)
  assert.doesNotMatch(text, /invoking the `rust-audit` tool/)
})
