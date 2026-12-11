// Budget exhaustion on the engines `review-budget-exhaustion.test.mjs` does NOT reach.
//
// That file drives the ONE road to a verdict under exhaustion that existed in tests: `review`'s lens
// phase collapses to `INCOMPLETE` (never Approve, realm #299), and its verify phase fails closed. The same defensive
// property — a run whose budget died mid-flight must never render as a clean approval — has other
// carriers, and each reaches it by a DIFFERENT mechanism. Pinning "review does the right
// thing" says nothing about the others: the whole point of the harness is that a property holds on a
// carrier only when it is executed on that carrier.
//
//   adversarial-review — a SOFT floor. It reads `budget.remaining()` and stops SPAWNING agents once
//                        it drops below BUDGET_FLOOR, collapsing to INCOMPLETE with NO throw at all.
//                        This is the one engine that reaches an INCOMPLETE verdict under exhaustion
//                        without a single refused dispatch — the opposite of review's behaviour.
//   triage-findings    — no verdict at all: the craft binary drives it, and a refused task or service step is a
//                        dead agent, so the binary is never told the Plan answered and no plan is named.
//   audit              — the same driver as triage-findings: a refused verifier is a dead agent, so the binary
//                        never ends the pass and no verdict is named.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { runEngine, CALL_SPEND, withPlan } from './engine-harness.mjs'

/** @typedef {import('./engine-harness.mjs').Call} Call */
/** A run's death as the harness rejects with it: the error, the trail of calls riding on it. @typedef {Error & { calls?: Call[] }} EngineDeath */

// ================= triage-findings: fail-closed, no plan =================
// The completing control: the craft binary (its service steps scripted) hands out a gather task, then the Plan task,
// then names the plan file. triage-findings has no Approve/Block verdict — its output is where the plan is — so the
// property is that a run whose budget died mid-flight never names a plan: the refused dispatches are dead agents and
// dead service steps, so the binary is never told the Plan answered, and the run either ends INCOMPLETE or dies with
// the budget's own throw.
/** A service agent's answer carrying `value` as stdout. @param {unknown} value */
const ran = value => ({ exitCode: 0, stdout: JSON.stringify(value), stderr: '' })
/** @param {string} id */
const tfTask = id => withPlan({ id, label: id, model: 'opus', kind: id, promptFile: `/r/${id}.md`, schemaFile: `/r/${id}.json`, answerFile: `/r/a/${id}.json` })
const TF_SCRIPT = {
  'step:resolve': { exitCode: 0, stdout: 'root=/p\nbin=/b/craft\n', stderr: '' },
  'step:start': ran({ run: '/r', done: false, tasks: [tfTask('gatherReport')] }),
  gatherReport: 'done',
  'step:submit:1': ran({ run: '/r', done: false, tasks: [tfTask('plan')] }),
  plan: 'done',
  'step:submit:2': ran({
    run: '/r',
    done: true,
    planFile: '/r/plan.json',
    recordFile: '/r/record.json',
    summary: 'PLAN-SUMMARY',
    answer: '## Triage\n\nThe plan is /r/plan.json — read that file for the plan (run /r).\n\nPLAN-SUMMARY',
  }),
  'log-run': { ok: true },
  '*': null,
}

test('triage-findings: budget exhausted at the Plan task fails the run closed — no plan is named', async () => {
  const control = await runEngine('triage-findings', { args: { report: '/store/r.md' }, script: TF_SCRIPT })
  assert.match(
    control.report,
    /The plan is \/r\/plan\.json[\s\S]*PLAN-SUMMARY/,
    'the control must complete and name the plan, or the abort below proves nothing',
  )
  assert.ok(!control.calls.some(c => c.threw), 'and nothing is refused under an unlimited budget')
  const planAt = control.calls.findIndex(c => c.label === 'plan')
  assert.ok(planAt > 0, 'the control must dispatch the Plan task after gathering — the wall below is placed at that index')

  const ended = await runEngine('triage-findings', { args: { report: '/store/r.md' }, script: TF_SCRIPT, budgetTotal: planAt * CALL_SPEND }).then(
    r => ({ report: r.report, calls: r.calls }),
    (/** @type {unknown} */ e) => ({ report: '', calls: /** @type {EngineDeath} */ (e).calls ?? [], died: /** @type {EngineDeath} */ (e).message }),
  )
  assert.ok(!/The plan is /.test(ended.report), `exhaustion at the Plan task must never name a plan: ${ended.report}`)
  const refused = ended.calls.filter((/** @type {import('./engine-harness.mjs').Call} */ c) => c.threw)
  assert.ok(refused[0]?.label === 'plan', `the FIRST refusal is the Plan dispatch — the task this test aims the exhaustion at (got '${refused[0]?.label}')`)
})

// ================= audit: fail-closed, no verdict =================
// The completing control: the craft binary hands out a lens task, then a verifier, then names the report with its
// verdict. A run whose budget died at the verifier never names a verdict: the refused dispatch is a dead agent, so the
// binary is never told the verifier answered, and the run either ends INCOMPLETE or dies with the budget's own throw.
const AU_SCRIPT = {
  'step:resolve': { exitCode: 0, stdout: 'root=/p\nbin=/b/craft\n', stderr: '' },
  'step:start': ran({ run: '/r', done: false, phase: 'lens', tasks: [tfTask('lens')] }),
  lens: 'done',
  'step:submit:1': ran({ run: '/r', done: false, phase: 'verify', tasks: [tfTask('verify')] }),
  verify: 'done',
  'step:submit:2': ran({ run: '/r', done: true, verdict: 'Approve', report: '/r/report.md', recordFile: '/r/record.json' }),
  'log-run': { ok: true },
  '*': null,
}

test('audit: budget exhausted at the verifier fails the run closed — no verdict is named', async () => {
  const control = await runEngine('audit', { args: {}, script: AU_SCRIPT })
  assert.match(control.report, /Verdict: Approve[\s\S]*\/r\/report\.md/, 'the control must complete and name the verdict, or the abort below proves nothing')
  assert.ok(!control.calls.some(c => c.threw), 'and nothing is refused under an unlimited budget')
  const verifyAt = control.calls.findIndex(c => c.label === 'verify')
  assert.ok(verifyAt > 0, 'the control must dispatch the verifier after the lens — the wall below is placed at that index')

  const ended = await runEngine('audit', { args: {}, script: AU_SCRIPT, budgetTotal: verifyAt * CALL_SPEND }).then(
    r => ({ report: r.report, calls: r.calls }),
    (/** @type {unknown} */ e) => ({ report: '', calls: /** @type {EngineDeath} */ (e).calls ?? [], died: /** @type {EngineDeath} */ (e).message }),
  )
  assert.ok(!/Verdict: /.test(ended.report), `exhaustion at the verifier must never name a verdict: ${ended.report}`)
  const refused = ended.calls.filter((/** @type {import('./engine-harness.mjs').Call} */ c) => c.threw)
  assert.ok(refused[0]?.label === 'verify', `the FIRST refusal is the verifier dispatch (got '${refused[0]?.label}')`)
})
