// The floor file's form as integrations/shared/config/stryker.config.mjs reads it; `cargo xtask check-mutation-floor` holds
// the same form on its side (cli/xtask/src/mutation_floor/floor.rs).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import { FLOOR_FILE, isExclusion, parseFloor } from './mutation-floor.mjs'

const MUTATE = ['integrations/shared/**/*.mjs', '!integrations/shared/**/*.test.mjs']
/** @param {number} b @returns {{ break: number, mutate: string[] }} */
const at = b => ({ break: b, mutate: MUTATE })

test('parseFloor: reads `break` as a percentage and `mutate` as globs, and refuses anything else', () => {
  // Both ends of the range are percentages, and so is a fraction: Stryker's `thresholds.break` takes any.
  for (const b of [0, 70, 72.5, 100]) assert.deepEqual(parseFloor(JSON.stringify(at(b))), at(b), String(b))
  const bad = [
    '{}',
    '{ "break": 70 }',
    '{ "break": "70", "mutate": ["a"] }',
    '{ "break": -1, "mutate": ["a"] }',
    '{ "break": 101, "mutate": ["a"] }',
    '{ "break": 100.5, "mutate": ["a"] }',
    '{ "break": 1e999, "mutate": ["a"] }',
    '{ "break": null, "mutate": ["a"] }',
    '{ "break": 70, "mutate": [] }',
    '{ "break": 70, "mutate": ["!a"] }',
    '{ "break": 70, "mutate": ["a", ""] }',
    '{ "break": 70, "mutate": ["a", { "length": 1 }] }',
    '{ "break": 70, "mutate": ["a", 1] }',
    '{ "break": 70, "mutate": ["a", "!b", "c"] }',
    '{ "break": 70, "mutate": ["!b", "a"] }',
    '{ "break": 70, "mutate": "a" }',
    '[70]',
    'not json',
  ]
  for (const text of bad)
    assert.throws(
      () => parseFloor(text),
      { message: `${FLOOR_FILE} must be { "break": <a percentage, 0 to 100>, "mutate": [<a glob to include>, …, <a "!" exclusion after them all>, …] }` },
      text,
    )
})

test('isExclusion: a glob starting with `!`, and only that', () => {
  assert.equal(isExclusion('!integrations/shared/x.mjs'), true)
  assert.equal(isExclusion('integrations/shared/!x.mjs'), false)
})

test('the committed floor file is readable', () => {
  assert.ok(parseFloor(fs.readFileSync(new URL('./mutation-floor.json', import.meta.url), 'utf8')).break > 0)
})
