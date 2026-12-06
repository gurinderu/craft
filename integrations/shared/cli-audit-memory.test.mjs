// Memory options cross the engine's shell boundary as data; a resume cannot replace them.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { auditStart } from './cli-audit-commands.mjs'
import { withArgs } from './cli-step-args.mjs'
import { engineArgsOf, runEngine, withPlan } from './engine-harness.mjs'
import { RESOLVED, pending, done, writes } from './audit-engine-script.mjs'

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
    assert.deepEqual(engineArgsOf(run, 'step:start'), { priorDecisions: [] })
    assert.equal(run.calls.filter(c => c.label === 'recall').length, 1)
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test("the engine's arguments survive Bash whole on the start's stdin, the launcher's records and recall among them", () => {
  const args = {
    priorDecisions: [{ title: "it's $(exit 91) `exit 92`", body: 'two\nlines', scope: '-src' }],
    _recalled: true,
    _recallDegraded: '-store unavailable',
    gate: false,
  }
  const command = withArgs(auditStart('capture', '9.9.9', '', ''), JSON.stringify(args))
  const out = spawnSync('bash', ['-c', `capture() { [ "$*" = "audit start --gate-budget 540 --record 9.9.9 --engine-args -" ] || exit 7; cat; }; ${command}`], {
    encoding: 'utf8',
  })
  assert.equal(out.status, 0, out.stderr)
  assert.deepEqual(JSON.parse(out.stdout), args)
})
