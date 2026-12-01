import { test } from 'vitest'
import assert from 'node:assert/strict'
import { MEMORY_RECALL_SCHEMA, readMemoryRecall, memoryRecord, memoryLine, memorySection, recallDecisions } from './memory-recall.mjs'
import { mergeRecall } from './memory-recall-launch.mjs'
import fs from 'node:fs'
import { fileURLToPath } from 'node:url'
import { RECALL_NOTE_MAX, forwardedDegraded, memoryDegradedNotes, pinnedUnavailableNote, recallNote } from './recall-degraded.mjs'
import { parsePriorDecisions } from './prior-decisions.mjs'

const Q = 'iskron_search(q: "craft_kind") answered: nodes for query «craft_kind» not found'
const REC = {
  id: 'decision-0d2edebb6f',
  kind: 'decision',
  title: 't',
  body: 'b',
  scope: 'src',
  status: 'active',
  date: '2026-10-01',
  author: 'a',
  commit: 'abc1234',
  links: [],
}
const PASSED = {
  kind: 'decision',
  title: 'passed one',
  body: 'b',
  scope: 'src',
  status: 'active',
  date: '2026-10-01',
  author: 'a',
  commit: 'abc1234',
  links: [],
}

test('the recall schema admits queryError and truncated as strings, beside every key a failed answer carries', () => {
  const s = /** @type {{ additionalProperties: boolean, properties: Record<string, { type: string }> }} */ (/** @type {unknown} */ (MEMORY_RECALL_SCHEMA))
  assert.equal(s.additionalProperties, false)
  assert.equal(s.properties['queryError']?.type, 'string')
  assert.equal(s.properties['truncated']?.type, 'string')
  for (const k of Object.keys({ backend: '', why: '', decisions: [], questions: [], rules: [], queryError: Q, truncated: '' }))
    assert.ok(Object.hasOwn(s.properties, k), k)
})

test("an empty recall naming a failed query keeps the agent's why, appends the query and reads as not read, degraded", () => {
  const failed = readMemoryRecall({ backend: 'mcp iskron', why: 'found by capability', decisions: [], queryError: Q }, 0)
  assert.equal(failed.memory.queryError, Q)
  assert.equal(
    memoryLine(failed.memory),
    `memory: not read — found by capability; recall found nothing — backend query may have failed: ${Q} (backend mcp iskron)`,
  )
  assert.deepEqual(memoryDegradedNotes(failed.memory), [
    `memory: not read — recall found nothing, backend query may have failed: ${Q}; none of the project's decisions or rules were applied`,
  ])
  assert.match(memorySection(failed.memory), /\n- ⚠️ degraded: memory: not read — recall found nothing/)
  const clean = readMemoryRecall({ backend: 'mcp iskron', why: 'no craft record in the store', decisions: [] }, 0)
  assert.equal(clean.memory.queryError, undefined)
  assert.match(memoryLine(clean.memory), /^memory: none — /)
  assert.deepEqual(memoryDegradedNotes(clean.memory), [])
  assert.doesNotMatch(memorySection(clean.memory), /degraded/)
})

test('a recall that partly failed applies its records and still reads as degraded, naming the failed call', () => {
  const found = readMemoryRecall({ backend: 'mcp iskron', why: 'w', decisions: [REC], queryError: Q }, 0)
  assert.equal(found.memory.source, 'recalled')
  assert.equal(found.decisions.length, 1)
  assert.equal(memoryLine(found.memory), `memory: recalled 1 decision(s) from mcp iskron (w; recall partly failed — backend query may have failed: ${Q})`)
  const merged = mergeRecall({ ...found, inactive: [] }, [], parsePriorDecisions)
  assert.deepEqual(memoryDegradedNotes(merged.memory), [
    `memory: recall partly failed — backend query may have failed: ${Q}; the 1 record(s) it returned were applied, others may be missing`,
  ])
})

test('a dead or thrown recall agent is named apart from a failed query, and degraded', async () => {
  const dead = readMemoryRecall(null, 0).memory
  assert.deepEqual([dead.queryError, dead.recallDied], [undefined, 'the recall agent died or returned no decision list'])
  assert.deepEqual(memoryDegradedNotes(dead), [
    "memory: not read — the recall agent died or returned no decision list; none of the project's decisions or rules were applied",
  ])
  const threw = await recallDecisions(() => Promise.reject(new Error('wall')), [], '')
  assert.equal(threw.memory.recallDied, 'the recall agent did not run (wall)')
  assert.match(memoryLine(threw.memory), /^memory: not read — the recall agent did not run/)
})

test('an empty recall truncated and failed at once still reads as not read', () => {
  const r = readMemoryRecall({ backend: 'kg', why: 'w', decisions: [], truncated: '0 of 12 shown', queryError: Q }, 0)
  assert.match(memoryLine(r.memory), /^memory: not read — /)
  assert.equal(memoryDegradedNotes(r.memory).length, 2)
})

test('a truncated empty recall reads as not read, degraded', () => {
  const r = readMemoryRecall({ backend: 'kg', why: 'w', decisions: [], truncated: '0 of 12 shown' }, 0)
  assert.equal(memoryLine(r.memory), 'memory: not read — w (backend kg); truncated — the backend held more than was read: 0 of 12 shown')
  assert.equal(memoryDegradedNotes(r.memory).length, 1)
})

test('the query error survives the merge with the launcher records and the run record, which the degraded note names', () => {
  const r = readMemoryRecall({ backend: 'mcp iskron', why: 'w', decisions: [], queryError: Q }, 0)
  const merged = mergeRecall({ ...r, inactive: [] }, [PASSED], parsePriorDecisions)
  assert.equal(merged.memory.queryError, Q)
  assert.equal(merged.memory.passed, 1)
  assert.equal(memoryRecord(merged.memory).queryError, Q)
  assert.match(
    memoryDegradedNotes(merged.memory)[0] ?? '',
    /; only the launcher's own records were applied \(1 accepted, less any the store's inactive records held back\)$/,
  )
})

test('a truncated answer applies its records, carries the note through the merge and reads as degraded', () => {
  const r = readMemoryRecall({ backend: 'mcp iskron', why: 'w', decisions: [REC], truncated: '12 found, 10 shown' }, 0)
  assert.equal(r.memory.source, 'recalled')
  assert.match(memoryLine(r.memory), /; truncated — the backend held more than was read: 12 found, 10 shown/)
  const merged = mergeRecall({ ...r, inactive: [] }, [], parsePriorDecisions)
  assert.equal(merged.memory.truncated, '12 found, 10 shown')
  assert.equal(memoryRecord(merged.memory).truncated, '12 found, 10 shown')
  assert.deepEqual(memoryDegradedNotes(merged.memory), [
    "memory: recall read only part of the backend's answer (12 found, 10 shown): the records past it were not applied",
  ])
})

test('a recall note is one line, kept to its bound', () => {
  assert.equal(recallNote('  a\n  b '), 'a b')
  assert.equal(recallNote(7), '')
  const kept = recallNote('é'.repeat(RECALL_NOTE_MAX + 20))
  assert.equal(kept.length, RECALL_NOTE_MAX)
  assert.ok(kept.endsWith('…'))
  assert.equal(recallNote('e'.repeat(RECALL_NOTE_MAX)), 'e'.repeat(RECALL_NOTE_MAX), 'a note of exactly the bound is kept whole')
  // A surrogate pair at the cut is kept whole or left out, never split.
  const astral = recallNote(`${'e'.repeat(RECALL_NOTE_MAX - 2)}😀😀`)
  assert.equal(astral, `${'e'.repeat(RECALL_NOTE_MAX - 2)}…`)
  assert.ok(!/[\uD800-\uDBFF](?![\uDC00-\uDFFF])/.test(astral))
  const r = readMemoryRecall({ backend: 'b', why: 'w', decisions: [], queryError: 'x'.repeat(RECALL_NOTE_MAX * 2) }, 0)
  assert.equal((r.memory.queryError ?? '').length, RECALL_NOTE_MAX)
  assert.equal(recallNote('a\u001b[31m\n b\u0085c'), 'a [31m b c')
})

test('the note a launching engine forwards is its degraded notes as one bounded line, without the memory prefix', () => {
  assert.equal(
    forwardedDegraded({ source: 'none', queryError: 'q', truncated: 't' }),
    "not read — recall found nothing, backend query may have failed: q; none of the project's decisions or rules were applied; recall read only part of the backend's answer (t): the records past it were not applied",
  )
  assert.equal(forwardedDegraded({ source: 'none' }), '')
  assert.ok(forwardedDegraded({ source: 'none', queryError: 'x'.repeat(400) }).length <= RECALL_NOTE_MAX)
})

test('a pinned backend the recall agent could not reach reads as not read, the launcher records given counted, as the binary says it', () => {
  const why = 'pinned backend unavailable: mcp iskron (no such server in this session)'
  const r = readMemoryRecall({ backend: 'none', why, decisions: [], questions: [], rules: [] }, 0)
  assert.equal(r.memory.pinnedUnavailable, why)
  assert.equal(memoryLine(r.memory), `memory: not read — ${why} (backend none)`)
  assert.deepEqual(memoryDegradedNotes(r.memory), [
    `memory: not read — the recall agent could not reach the pinned backend (${why}); the launcher passed no records (prior decisions: 0), so none of the project's decisions or rules were applied`,
  ])
  const merged = mergeRecall({ ...r, inactive: [] }, [PASSED], parsePriorDecisions)
  assert.equal(memoryRecord(merged.memory).pinnedUnavailable, why)
  assert.deepEqual(memoryDegradedNotes(merged.memory), [
    `memory: not read — the recall agent could not reach the pinned backend (${why}); only the 1 record(s) the launcher passed (prior decisions) were applied, less any the store's inactive records held back`,
  ])
  // Records read, or a why that does not open so, are no unreachable backend.
  assert.equal(readMemoryRecall({ backend: 'none', why, decisions: [REC] }, 0).memory.pinnedUnavailable, undefined)
  const clean = readMemoryRecall({ backend: 'mcp iskron', why: 'no record for these paths', decisions: [] }, 0)
  assert.equal(clean.memory.pinnedUnavailable, undefined)
  assert.deepEqual(memoryDegradedNotes(clean.memory), [])
})

test('the unreachable lead is read trimmed, in any case and after a none lead; nothing else is', () => {
  for (const why of [
    '  Pinned Backend Unavailable: mcp iskron ',
    'none — pinned backend unavailable: mcp iskron',
    'backend none — pinned backend unavailable: mcp iskron',
    'None: PINNED BACKEND UNAVAILABLE (mcp iskron)',
    'none pinned backend unavailable',
  ])
    assert.notEqual(pinnedUnavailableNote(why), '', why)
  for (const why of ['pinned backend available: mcp iskron', 'nonetheless pinned backend unavailable', 'the pinned backend unavailable was not the case'])
    assert.equal(pinnedUnavailableNote(why), '', why)
})

test('the lead is the one the recall prompt asks the agent to write', () => {
  const prompt = fs.readFileSync(fileURLToPath(new URL('../../content/prompts/memory-recall.md', import.meta.url)), 'utf8')
  const asked = /why opens with `([^`]+): `/.exec(prompt)?.[1]
  assert.ok(asked, 'the prompt no longer asks for the lead')
  assert.notEqual(pinnedUnavailableNote(`${asked}: mcp iskron`), '', asked)
})

test('a failed query beside the lead says not read once', () => {
  const r = readMemoryRecall({ backend: 'none', why: 'pinned backend unavailable: mcp iskron', decisions: [], queryError: Q }, 0)
  assert.equal(r.memory.pinnedUnavailable, undefined)
  const notes = memoryDegradedNotes(r.memory)
  assert.equal(notes.length, 1)
  assert.match(notes[0] ?? '', /^memory: not read — /)
})
