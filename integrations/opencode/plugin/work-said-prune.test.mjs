// When a 2.x session's record on disk may be pruned (work-said-prune.ts).
import { afterEach, test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { logBound, prunable } from './work-said-prune.ts'
import { saidStore } from './work-said-disk.ts'

/** @type {string[]} */
const made = []
afterEach(() => {
  for (const dir of made.splice(0)) fs.rmSync(dir, { recursive: true, force: true })
})
const tmp = () => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-said-prune-')))
  made.push(dir)
  return dir
}
const HOUR = 60 * 60 * 1000
const DAY = 24 * HOUR
const NOW = Date.parse('2026-12-10T12:00:00Z')

/** A stat of the log files by name: their birthtimes; absent where not named. @param {Record<string, number>} born */
const stats = born => (/** @type {string} */ file) => {
  const name = path.basename(file)
  return name in born ? { birthtimeMs: /** @type {number} */ (born[name]) } : undefined
}

test('the bound is when the oldest log file the binary still reads was born: the rotated copy first, else the log', () => {
  assert.equal(logBound('/h/.craft/hooks.jsonl', NOW, stats({ 'hooks.jsonl': NOW - HOUR, 'hooks.jsonl.1': NOW - 40 * DAY })), NOW - 40 * DAY)
  assert.equal(logBound('/h/.craft/hooks.jsonl', NOW, stats({ 'hooks.jsonl': NOW - 3 * DAY })), NOW - 3 * DAY, 'never rotated')
  assert.equal(logBound('/h/.craft/hooks.jsonl', NOW, stats({ 'hooks.jsonl.1': NOW - 2 * DAY })), NOW - 2 * DAY, 'between a rotation and the next line')
  assert.equal(logBound('/h/.craft/hooks.jsonl', NOW, stats({})), NOW, 'no log: the binary can find no line, so none holds a file back')
  assert.equal(logBound('/h/.craft/hooks.jsonl', NOW, stats({ 'hooks.jsonl.1': 0 })), NOW - 90 * DAY, 'no birthtime: a long window instead')
})

test('the bound reads the real files beside the record', () => {
  const home = tmp()
  const log = path.join(home, '.craft/hooks.jsonl')
  assert.equal(logBound(log, NOW), NOW)
  fs.mkdirSync(path.dirname(log), { recursive: true, mode: 0o700 })
  fs.writeFileSync(log, '{}\n')
  const born = fs.statSync(log).birthtimeMs
  if (born > 0) assert.equal(logBound(log, NOW), born)
})

test('a file goes only when it is a day old and its last write or touch came before the oldest line the log still holds', () => {
  const bound = NOW - 10 * DAY
  assert.equal(prunable(NOW - 20 * DAY, NOW, bound), true)
  assert.equal(prunable(NOW - 5 * DAY, NOW, bound), false, 'its said line may still be in the log')
  assert.equal(prunable(bound - HOUR, NOW, bound), false, 'within the slack of the hourly touch')
  assert.equal(prunable(bound - 2 * HOUR - 1, NOW, bound), true)
  assert.equal(prunable(NOW - DAY + 1, NOW, NOW), false, 'not a day old')
  assert.equal(prunable(NOW - DAY - 2 * HOUR - 1, NOW, NOW), true, 'no log holds anything back')
})

test('an idle session a day old whose said line is still in the log keeps its file across a restart', () => {
  const dir = path.join(tmp(), '.craft/said')
  const now = Date.now()
  const old = (now - 3 * DAY) / 1000
  // The log was born before the session was told: its said line is still there for the binary to find.
  const store = saidStore(
    dir,
    () => now,
    () => now - 10 * DAY,
  )
  store.write('ses_idle', ['craft: a'])
  fs.utimesSync(path.join(dir, 'ses_idle'), old, old)
  store.write('ses_new', ['craft: b'])
  assert.deepEqual(saidStore(dir).read('ses_idle'), ['craft: a'], 'a restarted plugin still reads it')
  // Born after it: the line is gone from the log, the binary will say it again, and the file may go.
  saidStore(
    dir,
    () => now,
    () => now - DAY,
  ).write('ses_next', ['craft: c'])
  assert.equal(fs.existsSync(path.join(dir, 'ses_idle')), false)
})

test('by default the store bounds its prune by the hook log beside the records directory', () => {
  const home = tmp()
  const dir = path.join(home, '.craft/said')
  fs.mkdirSync(path.join(home, '.craft'), { recursive: true, mode: 0o700 })
  fs.writeFileSync(path.join(home, '.craft/hooks.jsonl'), '{}\n')
  if (!(fs.statSync(path.join(home, '.craft/hooks.jsonl')).birthtimeMs > 0)) return
  saidStore(dir).write('ses_told', ['craft: a'])
  // Ten days on, the record is old, but the log born before it may still hold its line: it stays.
  saidStore(dir, () => Date.now() + 10 * DAY).write('ses_new', ['craft: b'])
  assert.equal(fs.existsSync(path.join(dir, 'ses_told')), true)
})
