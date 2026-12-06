// Every agent triage-findings spawns names its model (realm `@nick/craft`, node #553). An agent with
// no `model` runs on the launching session's model, so a triage started from a session on another model ran on that
// model throughout, its cost and judgement set by whoever launched it. These run the engine through the engine
// harness on paths that reach every dispatch they make and hold each dispatched agent — not a list of labels — to an
// explicit model, so a call added later without one fails here, then pin each step's own model. The review engine's
// pins (the model the binary names per task, the service steps' haiku) are covered by the `cli-review-*` tests.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { runEngine, withPlan } from './engine-harness.mjs'

/** @typedef {import('./engine-harness.mjs').Call} Call */

const MODELS = new Set(['opus', 'sonnet', 'haiku'])

/** The agent dispatches of a run: a nested `workflow()` is an engine, not an agent. @param {{ calls: Call[] }} r */
const agentCalls = r => r.calls.filter(c => c.label !== 'workflow')

/** @param {Call | undefined} c @returns {unknown} */
const modelIn = c => /** @type {{ model?: unknown }} */ (c?.opts ?? {}).model

/** @param {{ calls: Call[] }} r */
function assertPinned(r) {
  const unpinned = agentCalls(r)
    .filter(c => {
      const m = modelIn(c)
      return typeof m !== 'string' || !MODELS.has(m)
    })
    .map(c => c.label)
  assert.deepEqual(unpinned, [], 'every spawned agent names its model')
}

/** @param {{ calls: Call[] }} r @param {string} label @returns {unknown} */
const modelOf = (r, label) => modelIn(r.calls.find(c => c.label === label || c.label.startsWith(`${label}:`) || c.label.startsWith(`${label}#`)))

/** A service agent's answer carrying `value` as stdout. @param {unknown} value */
const ran = value => ({ exitCode: 0, stdout: typeof value === 'string' ? value : JSON.stringify(value), stderr: '' })
/** A task of the triage's binary, on the model it names. @param {string} id @param {string} model @param {string} kind */
const triageTask = (id, model, kind) =>
  withPlan({ id, label: id, model, kind, promptFile: `/r/${id}.md`, schemaFile: `/r/${id}.json`, answerFile: `/r/a/${id}.json` })

// The triage's agents are the binary's tasks, each on the model the binary names (craft-triage holds them to the engine's
// table: sonnet for extraction and lookup, opus for the judgement against the code and the plan), and the service
// steps that run the binary, on haiku; a run the binary never finished adds the step that has the binary file its
// record, a service step on haiku too.
test('triage-findings: every agent it spawns — service steps, the binary’s tasks, the filing step — names its model', async () => {
  const tasks = [triageTask('gather-report', 'sonnet', 'gatherReport'), triageTask('recall', 'sonnet', 'recall'), triageTask('validate-0', 'opus', 'validate')]
  const r = await runEngine('triage-findings', {
    args: { report: '/r.md' },
    script: {
      'step:resolve': ran('root=/p\nbin=/b/craft\n'),
      'step:start': ran({ run: '/r', done: false, phase: 'gather', tasks }),
      'gather-report': 'done',
      recall: 'done',
      'validate-0': 'done',
      'step:submit:1': ran({ run: '/r', done: false, phase: 'plan', tasks: [triageTask('plan', 'opus', 'plan')] }),
      plan: 'done',
      'step:submit:2': null,
      'step:recover': null,
      'step:unfinished': ran({ filed: true, lost: [] }),
    },
  })
  for (const l of ['step:resolve', 'step:start', 'gather-report', 'recall', 'validate-0', 'plan', 'step:recover', 'step:unfinished'])
    assert.ok(
      r.calls.some(c => c.label === l || c.label.startsWith(`${l}:`) || c.label.startsWith(`${l}#`)),
      `the run reaches ${l}`,
    )
  assertPinned(r)
  for (const l of ['gather-report', 'recall']) assert.equal(modelOf(r, l), 'sonnet', l)
  for (const l of ['validate-0', 'plan']) assert.equal(modelOf(r, l), 'opus', l)
  for (const l of ['step:start', 'step:submit', 'step:recover', 'step:unfinished']) assert.equal(modelOf(r, l), 'haiku', l)
})
