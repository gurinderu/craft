// A host tool's named arguments as `craft triage|audit run`'s flags: the order, the repeated path, the switches, the
// recall's why, a host's own extra flag, and each refusal; OpenCode's declared argument lists are these.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { AUDIT_ARGS, TRIAGE_ARGS, runFlags } from './craft-run-flags.mjs'
import { AUDIT_ARGS as OPENCODE_AUDIT } from '../opencode/plugin/audit.ts'
import { TRIAGE_ARGS as OPENCODE_TRIAGE } from '../opencode/plugin/triage-findings.ts'

test('valued arguments in the list order, blank ones left out, then the switches, then the recall degraded', () => {
  assert.deepEqual(
    runFlags('audit', { 'recall-degraded': 'store down', recall: 'false', dimensions: ' true ', run: '', 'prior-decisions': '/p.json', path: 'a "b c"' }),
    {
      flags: ['--path', 'a', '--path', 'b c', '--prior-decisions', '/p.json', '--no-recall', '--recall-degraded=store down'],
    },
  )
  assert.deepEqual(runFlags('triage', { concurrency: 3, pr: '12', report: '/r.md', base: undefined }), {
    flags: ['--report', '/r.md', '--pr', '12', '--concurrency', '3'],
  })
  assert.deepEqual(runFlags('audit', { dimensions: false, recall: true }), { flags: ['--no-dimensions'] })
  assert.deepEqual(runFlags('audit', {}), { flags: [] })
})

test("a host's own argument joins the kind's; a name of the other kind's, or of none, is refused", () => {
  assert.deepEqual(runFlags('triage', { report: '/r.md', thinking: 'low' }, ['thinking']), { flags: ['--report', '/r.md', '--thinking', 'low'] })
  assert.deepEqual(runFlags('triage', { thinking: 'low' }), { refused: '`thinking` refused: no `craft triage run` argument of that name. Nothing ran.' })
  assert.deepEqual(runFlags('triage', { recall: 'false', path: 'x' }), {
    refused: '`recall`, `path` refused: no `craft triage run` argument of that name. Nothing ran.',
  })
})

test('a value that is not text, or a switch neither true nor false, is refused', () => {
  assert.deepEqual(runFlags('audit', { path: ['a'] }), { refused: 'path refused: not text. Nothing ran.' })
  assert.deepEqual(runFlags('audit', { recall: 'no' }), { refused: 'recall="no" refused: not "true" or "false". Nothing ran.' })
})

test("OpenCode's tools declare exactly these arguments", () => {
  assert.deepEqual([...OPENCODE_TRIAGE], [...TRIAGE_ARGS])
  assert.deepEqual([...OPENCODE_AUDIT], [...AUDIT_ARGS])
})
