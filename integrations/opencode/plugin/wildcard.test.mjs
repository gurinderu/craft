// The wildcard matcher of an agent file's patterns (wildcard.ts): `*` any run of characters, everything else itself.
// Its cases are content/parity/wildcard-cases.json, which the binary's matcher is held to as well.
import { readFileSync } from 'node:fs'
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { wildcard } from './wildcard.ts'

/** @type {{ cases: { pattern: string, name: string, match: boolean }[] }} */
const PARITY = JSON.parse(readFileSync(new URL('../../../content/parity/wildcard-cases.json', import.meta.url), 'utf8'))

test('every case of wildcard-cases.json matches as it says', () => {
  assert.ok(PARITY.cases.length >= 51)
  for (const { pattern, name, match } of PARITY.cases) assert.equal(wildcard(pattern, name), match, `${pattern} ~ ${name}`)
})
