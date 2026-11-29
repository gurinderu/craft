// The gate's reader of a built engine's position (integrations/shared/engine-locate.mjs) over the real bundled review
// engine: its positions land on the very token in integrations/claude-code/src/ or integrations/shared/, and agree with
// Node's own source-map reader. The VLQ decoding by hand is the craft binary's tests' (cli/crates/craft-engine-map/src/tests.rs).
import { afterAll, test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import { SourceMap } from 'node:module'
import path from 'node:path'
import { locate } from './engine-locate.mjs'
import { ROOT } from './repo-root.mjs'
import { authoredText } from './engine-harness.mjs'

// The real bundle and the files its map names, as written, in a tree of their own: an in-place mutation run
// rewrites the checkout's copies (integrations/shared/engine-harness.mjs, authoredText), and these places are lines of the originals.
const AUTHORED = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-source-map-real-'))
const MAP = JSON.parse(fs.readFileSync(path.join(ROOT, 'integrations', 'claude-code', 'workflows', 'review.js.map'), 'utf8'))
for (const rel of [
  'integrations/claude-code/workflows/review.js',
  'integrations/claude-code/workflows/review.js.map',
  ...MAP.sources.map((/** @type {string} */ s) => path.posix.join('workflows', s)),
]) {
  fs.mkdirSync(path.dirname(path.join(AUTHORED, rel)), { recursive: true })
  fs.writeFileSync(path.join(AUTHORED, rel), authoredText(rel))
}
afterAll(() => fs.rmSync(AUTHORED, { recursive: true, force: true }))

/** The 1-based line and column of the first `needle` in workflows/review.js. @param {string} needle */
function positionOf(needle) {
  const lines = fs.readFileSync(path.join(AUTHORED, 'integrations', 'claude-code', 'workflows', 'review.js'), 'utf8').split('\n')
  const line = lines.findIndex(l => l.includes(needle))
  return { line: line + 1, column: /** @type {string} */ (lines[line]).indexOf(needle) + 1 }
}

test("a position in the bundle reads back to the engine's own line, and to integrations/shared/ for bundled code", () => {
  const call = positionOf('runCliReview({args')
  const at = locate(AUTHORED, 'review', call.line, call.column)
  assert.equal(at.file, 'integrations/claude-code/src/review.js')
  const src = fs.readFileSync(path.join(AUTHORED, at.file), 'utf8').split('\n')[at.line - 1]
  assert.equal(src?.slice(at.column - 1).startsWith('runCliReview('), true, 'the very token')
  const lib = positionOf('async function drive(')
  const inLib = locate(AUTHORED, 'craft:review', lib.line, lib.column)
  assert.equal(inLib.file, 'integrations/shared/cli-review-steps.mjs')
  assert.match(/** @type {string} */ (inLib.text), /async function drive\(/)
})

test("sampled positions read back as Node's own source-map reader reads them, on the same line", () => {
  const node = new SourceMap(MAP)
  const lines = fs.readFileSync(path.join(AUTHORED, 'integrations', 'claude-code', 'workflows', 'review.js'), 'utf8').split('\n')
  let compared = 0
  for (let line = 0; line < lines.length; line += 7) {
    for (const column of [0, 4, 20]) {
      const e = /** @type {{ generatedLine?: number, originalSource: string, originalLine: number, originalColumn: number }} */ (node.findEntry(line, column))
      if (e.generatedLine !== line) continue
      const at = locate(AUTHORED, 'review', line + 1, column + 1)
      assert.deepEqual([at.file.split('/').pop(), at.line, at.column], [path.basename(e.originalSource), e.originalLine + 1, e.originalColumn + 1])
      compared++
    }
  }
  assert.ok(compared > 50, `compared ${compared}`)
})

test('a missing map and an unmapped position are said plainly', () => {
  assert.throws(() => locate(AUTHORED, 'review', 1, 1), /maps to no source — the banner/)
  assert.throws(() => locate(AUTHORED, 'no-such-engine', 1, 1), /integrations\/claude-code\/workflows\/no-such-engine\.js\.map is absent/)
})
