// An engine's `whenToUse` names the arguments that matter and the skill that says how to set each: every argument it
// names is one that skill names in code (`key` or `key=`), so a reworded meta cannot name an argument the skill — held to
// the binary's own lists by `check-skills` — does not take (realm @nick/craft, node #945).
import fs from 'node:fs'
import { test } from 'vitest'
import assert from 'node:assert/strict'

const SRC = 'integrations/claude-code/src'

/** Each engine, the skill its `whenToUse` names for its arguments, and that skill's file a Claude Code session reads. */
const ENGINES = [
  { engine: 'review', skill: 'craft:craft', file: 'skills/craft/claude-code.md' },
  { engine: 'triage-findings', skill: 'craft:addressing-findings', file: 'skills/addressing-findings/SKILL.md' },
  { engine: 'audit', skill: 'craft:audit', file: 'skills/audit/SKILL.md' },
]

/** @param {string} engine */
const whenToUse = engine => {
  const src = fs.readFileSync(`${SRC}/${engine}.js`, 'utf8')
  const raw = src.match(/\n {2}whenToUse: '((?:[^'\\]|\\.)*)'/)?.[1]
  assert.ok(raw != null, `${engine} has no meta.whenToUse`)
  return raw.replace(/\\'/g, "'")
}

/**
 * The arguments `text` names after `Args`, to the end of that sentence: each `key=`, and the first word of each item a
 * `;` or `,` separates, what parentheses or angle brackets hold left out.
 * @param {string} text
 */
function argsOf(text) {
  const from = text.search(/\bArgs\b/)
  if (from < 0) return []
  const rest = text.slice(from)
  const list = rest
    .slice(rest.indexOf(':') + 1, rest.search(/\.\s/) < 0 ? undefined : rest.search(/\.\s/))
    .replace(/\([^)]*\)/g, '')
    .replace(/<[^>]*>/g, '')
  const keys = new Set([...list.matchAll(/\b([A-Za-z_][A-Za-z]*)=/g)].map(m => String(m[1])))
  for (const item of list.split(/[;,]/)) {
    const first = item.trim().match(/^([A-Za-z_][A-Za-z]*)\b/)?.[1]
    if (first != null) keys.add(first)
  }
  return [...keys]
}

test('the arguments of a whenToUse are read: each key= and each item first word', () => {
  assert.deepEqual(argsOf('A diff. Args (optional): repo=<a, b>; depth=light|full; fresh=true (x, y). Every argument: s.').sort(), ['depth', 'fresh', 'repo'])
  assert.deepEqual(argsOf('Args: path, batchBytes, gate=false; run=<dir> alone goes on. Each: s.').sort(), ['batchBytes', 'gate', 'path', 'run'])
  assert.deepEqual(argsOf('Args: report=<path> and/or pr=<number>; base=<ref>. How: s.').sort(), ['base', 'pr', 'report'])
  assert.deepEqual(argsOf('No arguments named here.'), [])
})

for (const { engine, skill, file } of ENGINES) {
  test(`${engine}: whenToUse names ${skill} and only arguments it names`, () => {
    const text = whenToUse(engine)
    assert.ok(text.includes(`the ${skill} skill`), `${engine}: ${text}`)
    const args = argsOf(text)
    assert.ok(args.length >= 5, `${engine}: ${String(args)}`)
    const said = fs.readFileSync(file, 'utf8')
    for (const key of args) assert.ok(said.includes(`\`${key}\``) || said.includes(`\`${key}=`), `${engine}: ${key} is not in ${file}`)
  })
}
