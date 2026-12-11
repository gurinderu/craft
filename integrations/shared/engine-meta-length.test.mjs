// Claude Code shows an engine's `description` in its workflow list and loads `whenToUse` with it, so both stay
// short: what the engine does and when to launch it. The arguments in full live in the skill that launches it.
import fs from 'node:fs'
import { test } from 'vitest'
import assert from 'node:assert/strict'

const SRC = 'integrations/claude-code/src'
// Each key's single-quoted literal in the meta, read as the enrich-cost launchers test reads `whenToUse`.
const LIMITS = [
  { key: 'description', max: 200, pattern: /\n {2}description: '((?:[^'\\]|\\.)*)'/ },
  { key: 'whenToUse', max: 800, pattern: /\n {2}whenToUse: '((?:[^'\\]|\\.)*)'/ },
]

const engines = fs.readdirSync(SRC).filter(f => f.endsWith('.js'))

test('every engine is read', () => {
  assert.ok(engines.length >= 4, `${SRC} holds ${String(engines.length)} engines`)
})

for (const engine of engines) {
  for (const { key, max, pattern } of LIMITS) {
    test(`${engine}: meta.${key} is at most ${String(max)} characters`, () => {
      const raw = fs.readFileSync(`${SRC}/${engine}`, 'utf8').match(pattern)?.[1]
      assert.ok(raw != null, `${engine} has no meta.${key}`)
      const text = raw.replace(/\\'/g, "'")
      assert.ok(text.length <= max, `${engine}: meta.${key} is ${String(text.length)} characters, over ${String(max)}`)
    })
  }
}
