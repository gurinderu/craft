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
  assert.deepEqual(locate(AUTHORED, 'craft-review:review', lib.line, lib.column), inLib, "the plugin's other name")
  for (const other of ['craft-reviewer:review', 'my-craft-review:review', 'my-craft:review'])
    assert.throws(() => locate(AUTHORED, other, lib.line, lib.column), /is absent/, other)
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

// The fixtures of the craft binary's own refusals (cli/crates/craft-engine-map/src/tests/integrity.rs): a plugin root
// in a scratch directory of its own, so a source can stand outside it, with workflows/span.js.map over `sources`.
const LINE = 'const first = 1; const second = 2;'
/** @type {string[]} */
const SCRATCH = []
afterAll(() => {
  for (const dir of SCRATCH) fs.rmSync(dir, { recursive: true, force: true })
})
/** @param {string[]} sources @param {string} mappings */
function fixture(sources, mappings) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-engine-locate-'))
  SCRATCH.push(dir)
  const root = path.join(dir, 'plugin')
  fs.mkdirSync(path.join(root, 'workflows'), { recursive: true })
  fs.writeFileSync(path.join(root, 'workflows', 'span.js.map'), JSON.stringify({ version: 3, sources, names: [], mappings }))
  fs.writeFileSync(path.join(root, 'source.js'), `${LINE}\n`)
  return { dir, root }
}
/** @param {string} root @param {number} column */
const place = (root, column) => {
  const at = locate(root, 'span', 1, column)
  return [at.file, at.line, at.column, at.text]
}
const UNMAPPED = /workflows\/span\.js:1:\d+ maps to no source/

test('a generated-only segment ends the mapping before it until the next mapped one', () => {
  const { root } = fixture(['../source.js'], 'AAAA,C,EAAE')
  assert.deepEqual(place(root, 1), ['source.js', 1, 1, LINE])
  assert.throws(() => locate(root, 'span', 1, 2), UNMAPPED)
  assert.throws(() => locate(root, 'span', 1, 3), UNMAPPED)
  assert.deepEqual(place(root, 4), ['source.js', 1, 3, LINE])
})

test('a segment of any arity but one, four or five is refused', () => {
  for (const [bad, fields] of /** @type {const} */ ([
    ['AA', 2],
    ['AAA', 3],
    ['AAAAAA', 6],
  ])) {
    const { root } = fixture(['../source.js'], `AAAA,${bad}`)
    assert.throws(() => locate(root, 'span', 1, 1), { message: `source map segment '${bad}' has ${fields} fields — a segment has 1, 4 or 5` })
  }
  assert.deepEqual(place(fixture(['../source.js'], 'AAAAA').root, 1), ['source.js', 1, 1, LINE])
})

test('a source resolving outside the root keeps its place but gives none of its text', () => {
  const { dir, root } = fixture(['../../outside.js', '../source.js', '../../plugin-x/y.js', '../..inside.js'], 'AAAA,CCAA,CCAA,CCAA')
  fs.writeFileSync(path.join(dir, 'outside.js'), 'secret\n')
  fs.writeFileSync(path.join(root, '..inside.js'), `${LINE}\n`)
  fs.mkdirSync(path.join(dir, 'plugin-x'))
  fs.writeFileSync(path.join(dir, 'plugin-x', 'y.js'), 'secret\n')
  assert.deepEqual(place(root, 1), ['../outside.js', 1, 1, null])
  assert.deepEqual(place(root, 2), ['source.js', 1, 1, LINE])
  assert.deepEqual(place(root, 3), ['../plugin-x/y.js', 1, 1, null], 'a sibling sharing the root name as a prefix is outside')
  assert.deepEqual(place(root, 4), ['..inside.js', 1, 1, LINE], 'a name starting with two dots is inside')
})

test.skipIf(process.platform === 'win32')('a source linked out of the root gives no text, one linked within it does', () => {
  const { dir, root } = fixture(['../out.js', '../in.js', '../dir/x.js'], 'AAAA,CCAA,CCAA')
  fs.writeFileSync(path.join(dir, 'outside.js'), 'secret\n')
  fs.mkdirSync(path.join(dir, 'dir'))
  fs.writeFileSync(path.join(dir, 'dir', 'x.js'), 'secret\n')
  fs.symlinkSync(path.join(dir, 'outside.js'), path.join(root, 'out.js'))
  fs.symlinkSync(path.join(root, 'source.js'), path.join(root, 'in.js'))
  fs.symlinkSync(path.join(dir, 'dir'), path.join(root, 'dir'))
  assert.deepEqual(place(root, 1), ['out.js', 1, 1, null])
  assert.deepEqual(place(root, 2), ['in.js', 1, 1, LINE])
  assert.deepEqual(place(root, 3), ['dir/x.js', 1, 1, null])
  const linkedRoot = path.join(dir, 'linked-plugin')
  fs.symlinkSync(root, linkedRoot)
  assert.deepEqual(place(linkedRoot, 2), ['in.js', 1, 1, LINE], 'a root reached through a link reads its own sources')
})

test('a source that is a directory inside the root gives no text', () => {
  const { root } = fixture(['../inner'], 'AAAA')
  fs.mkdirSync(path.join(root, 'inner'))
  assert.deepEqual(place(root, 1), ['inner', 1, 1, null])
})

test('a missing map and an unmapped position are said plainly', () => {
  assert.throws(() => locate(AUTHORED, 'review', 1, 1), /maps to no source — the banner/)
  assert.throws(() => locate(AUTHORED, 'no-such-engine', 1, 1), /integrations\/claude-code\/workflows\/no-such-engine\.js\.map is absent/)
})
