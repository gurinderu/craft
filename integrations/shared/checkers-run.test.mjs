// The delivery-parity gate as a command, run in-process (realm @nick/craft, #172): each
// passes a clean copy of this repository's inputs and fails the same copy with one defect planted.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { run as checkParity } from './check-delivery-parity.mjs'

const REPO = path.resolve(import.meta.dirname, '../..')

/** @param {string[]} dirs  copied from this checkout @returns {string} */
function copyOf(dirs) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-chk-'))
  for (const d of dirs) fs.cpSync(path.join(REPO, d), path.join(root, d), { recursive: true })
  return root
}

/** @param {string} root @param {(root: string) => Promise<void>} body */
async function inside(root, body) {
  try {
    await body(root)
  } finally {
    fs.rmSync(root, { recursive: true, force: true })
  }
}

test('check-delivery-parity: paired agents pass; an agent shipped for one delivery only fails', () =>
  inside(copyOf(['integrations/claude-code/agents', 'integrations/opencode/agents']), async root => {
    const clean = checkParity([], process.env, root)
    assert.equal(clean.exitCode, 0, clean.stderr.join('\n'))
    fs.rmSync(path.join(root, 'integrations', 'opencode', 'agents', 'rust-miri.md'))
    const r = checkParity([], process.env, root)
    assert.equal(r.exitCode, 1)
    assert.ok(r.stderr.some(l => l.includes('rust-miri')))
  }))

test('check-delivery-parity: no agents at all fails instead of passing vacuously', () =>
  inside(copyOf(['integrations/opencode/agents']), async root => {
    fs.mkdirSync(path.join(root, 'integrations', 'claude-code', 'agents'), { recursive: true })
    const r = checkParity([], process.env, root)
    assert.equal(r.exitCode, 1)
    assert.deepEqual(r.stdout, [])
  }))
