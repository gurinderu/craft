// Memory options cross the engine's shell boundary as data; a resume cannot replace them.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { readAuditOptions } from './cli-audit-options.mjs'
import { auditStart } from './cli-audit-commands.mjs'
import { runEngine, withPlan } from './engine-harness.mjs'
import { RESOLVED, pending, done, writes, command } from './audit-engine-script.mjs'

test('the audit engine runs recall with memory tools and the subsequent judges on the lean agent', async () => {
  const dir = mkdtempSync(join(tmpdir(), 'craft-audit-memory-'))
  const task = (/** @type {string} */ kind) =>
    withPlan({
      id: kind,
      kind,
      label: kind,
      model: 'sonnet',
      promptFile: `${dir}/tasks/${kind}.md`,
      schemaFile: `${dir}/tasks/${kind}.schema.json`,
      answerFile: `${dir}/answers/${kind}.json`,
    })
  try {
    const run = await runEngine('audit', {
      args: { priorDecisions: [] },
      script: {
        'step:resolve': RESOLVED,
        'step:start': pending(dir, [task('recall')]),
        recall: writes({ decisions: [], backend: 'fixture', why: 'empty' }),
        'step:submit:1': pending(dir, [task('match')], 'match'),
        match: writes({ verdicts: [] }),
        'step:submit:2': pending(dir, [task('rule')], 'rule'),
        rule: writes({ verdicts: [] }),
        'step:submit:3': done(dir),
      },
    })
    assert.equal(run.calls.find(c => c.label === 'recall')?.opts.agentType, undefined)
    for (const kind of ['match', 'rule']) assert.equal(run.calls.find(c => c.label === kind)?.opts.agentType, 'craft:review-task')
    assert.match(command(run, 'step:start'), /--prior-decisions/)
    assert.equal(run.calls.filter(c => c.label === 'recall').length, 1)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('prior decisions survive Bash quoting and the launcher recall flags reach the start', () => {
  const prior = [{ title: "it's $(exit 91) `exit 92`", body: 'two\nlines', scope: '-src' }]
  const read = readAuditOptions({ priorDecisions: prior, _recalled: true, _recallDegraded: '-store unavailable', gate: false })
  assert.ok('options' in read)
  const command = auditStart('capture', read.options, '9.9.9', '', '')
  const out = spawnSync(
    'bash',
    ['-c', `capture() { while [ "$#" -gt 0 ]; do if [ "$1" = --prior-decisions ]; then shift; cat "$1"; return; fi; shift; done; }; ${command}`],
    { encoding: 'utf8' },
  )
  assert.equal(out.status, 0, out.stderr)
  assert.deepEqual(JSON.parse(out.stdout), prior)
  assert.match(command, /--no-recall --recall-degraded='-store unavailable'/)
  const defaults = readAuditOptions({})
  assert.ok('options' in defaults)
  assert.doesNotMatch(auditStart('capture', defaults.options, '9.9.9', '', ''), /--(?:no-recall|prior-decisions|recall-degraded)/)
})

test('bad recall values and memory options beside a resume are refused before launch', () => {
  for (const given of [
    { _recalled: 'true' },
    { _recalled: 1 },
    { _recallDegraded: 'down' },
    { _recalled: true, _recallDegraded: '' },
    { _recalled: true, _recallDegraded: 'two\nlines' },
    { run: '/r', priorDecisions: [] },
    { run: '/r', _recalled: false },
    { run: '/r', _recalled: true, _recallDegraded: 'down' },
  ]) {
    const read = readAuditOptions(given)
    assert.ok('refused' in read, JSON.stringify(given))
    assert.ok(read.refused.length, JSON.stringify(given))
  }
})
