// craft's pi extension against a stand-in pi: the tools it registers, run through the real bin/craft wrapper onto a
// fake binary (CRAFT_BIN) that keeps its argv and prints a run's events and answer; pi's Text component replaced by a
// recording one.
import { afterEach, beforeEach, test, vi } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import craftTools from './pi-extension.mjs'
import { summaryLines } from './run-tool.mjs'
import { writeExecutable } from '../shared/write-executable.mjs'

vi.mock('@earendil-works/pi-tui', () => ({
  Text: class {
    /** @type {string} */
    text
    /** @param {string} text */
    constructor(text) {
      this.text = text
    }
  },
}))

const EVENTS = [
  { type: 'round', round: 1, phase: 'lenses', tasks: 1 },
  { type: 'task_started', id: 't1', label: 'a', agent: null, model: null, tier: 'opus' },
  { type: 'result', verdict: 'Block', report: '/r/report.md', run: '/r', findings: 1, exit_code: 0 },
]
const ANSWER = '## Verdict\n\n⛔ Block\n\n## Findings\n\n- [High] a.rs:3 — bug'
const PLAN = { type: 'triage_result', plan_file: '/r/plan.json', summary: '1 accepted', run: '/r', stopped: null, exit_code: 0 }
const AUDITED = { type: 'audit_result', verdict: 'Warning', report: '/r/report.md', unread: null, unjudged: null, run: '/r', stopped: null, exit_code: 0 }
const THEME = { fg: (/** @type {string} */ c, /** @type {string} */ t) => `<${c}>${t}`, bold: (/** @type {string} */ t) => `*${t}*` }
const CTX = { cwd: os.tmpdir(), hasUI: false }

/** @type {Record<string, Record<string, any>>} */
let tools = {}
const saved = process.env['CRAFT_BIN']

/**
 * A stand-in binary named by CRAFT_BIN: its argv kept one word a line, `events` said on stderr, `answer` printed, `code`
 * its exit. Returns the file its argv lands in.
 * @param {object[]} events @param {string} answer @param {number} [code]
 */
function binary(events, answer, code = 0) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-pi-'))
  const bin = path.join(dir, 'craft')
  fs.writeFileSync(path.join(dir, 'answer'), answer)
  const said = events.map(e => `echo '${JSON.stringify(e)}' >&2`).join('\n')
  writeExecutable(bin, `#!/bin/sh\nfor a in "$@"; do printf '%s\\n' "$a"; done > "${dir}/argv"\n${said}\ncat "${dir}/answer"\nexit ${code}\n`)
  process.env['CRAFT_BIN'] = bin
  return path.join(dir, 'argv')
}

const argvOf = (/** @type {string} */ file) => fs.readFileSync(file, 'utf8').trimEnd().split('\n')

beforeEach(() => {
  tools = {}
  craftTools({
    registerTool: t => {
      tools[t.name] = t
    },
  })
})
afterEach(() => {
  if (saved === undefined) delete process.env['CRAFT_BIN']
  else process.env['CRAFT_BIN'] = saved
})

test('the extension registers the review, the triage and the audit, each refusing any parameter it does not name', () => {
  assert.deepEqual(Object.keys(tools), ['craft_review', 'craft_triage', 'craft_audit'])
  for (const tool of Object.values(tools)) assert.equal(tool['parameters'].additionalProperties, false)
  assert.deepEqual(Object.keys(tools['craft_review']?.['parameters'].properties), ['args'])
  assert.ok(tools['craft_triage']?.['parameters'].properties.thinking, "pi's own thinking level")
  assert.ok(tools['craft_audit']?.['parameters'].properties['recall-degraded'])
  for (const name of ['recall', 'recall-degraded']) assert.ok(tools['craft_triage']['parameters'].properties[name], name)
  for (const name of ['craft_triage', 'craft_audit']) {
    const d = tools[name]?.['description'] ?? ''
    assert.match(
      d,
      /cannot reach an MCP store, so always recall first in this session, write the records \(possibly `\[\]`, in the `priorDecisions` shape\) to a JSON file and pass `prior-decisions` with `recall` "false", and `recall-degraded` if that recall failed or was cut short\./,
      name,
    )
    assert.doesNotMatch(d, /if the project's memory store is an MCP store|otherwise pass no memory arguments/, name)
    assert.match(d, /On a resume \(`run`\) pass no memory arguments\./, name)
  }
})

test('`recall` "false" is for a new run only, whatever the store', () => {
  for (const name of ['craft_triage', 'craft_audit']) {
    const recall = tools[name]?.['parameters'].properties.recall?.description ?? ''
    assert.match(recall, /always "false" on a new run, beside the records this session recalled; never on a resume \(`run`\)\./, name)
    assert.doesNotMatch(recall, /\(an MCP memory store\)/, name)
  }
})

test("the triage's recall arguments are `craft triage run`'s --no-recall and --recall-degraded=<why>", async () => {
  const argv = binary(EVENTS, ANSWER)
  const params = { pr: '12', recall: 'false', 'prior-decisions': '/p.json', 'recall-degraded': 'store down' }
  await tools['craft_triage']?.['execute']('id', params, undefined, undefined, CTX)
  assert.deepEqual(argvOf(argv), [
    ...['triage', 'run', '--backend', 'pi', '--events', 'json'],
    ...['--pr', '12', '--prior-decisions', '/p.json', '--no-recall', '--recall-degraded=store down'],
  ])
})

test('the review runs the binary with the pi backend and its flags, streams progress and answers with the verdict', async () => {
  const argv = binary(EVENTS, ANSWER)
  const tool = tools['craft_review'] ?? {}
  /** @type {string[]} */
  const updates = []
  const result = await tool['execute']('id', { args: '--base main --depth light' }, undefined, (/** @type {any} */ r) => updates.push(r.content[0].text), {
    cwd: os.tmpdir(),
    hasUI: true,
  })
  assert.deepEqual(argvOf(argv), ['review', 'run', '--backend', 'pi', '--events', 'json', '--base', 'main', '--depth', 'light'])
  assert.deepEqual(updates, ['craft review: lenses, round 1 — 0 running, 0 done', 'craft review: lenses, round 1 — 1 running, 0 done'])
  assert.equal(result.content[0].text, ANSWER)
  assert.deepEqual(result.details.summary, { verdict: 'Block', report: '/r/report.md', run: '/r', findings: ['- [High] a.rs:3 — bug'] })
  assert.equal(result.isError, undefined)
  const drawn = tool['renderResult'](result, { isPartial: false, expanded: false }, THEME)
  assert.equal(drawn.text, '<error>*Block*\n<muted>- [High] a.rs:3 — bug\n<dim>report: /r/report.md')
})

test('without a UI no progress is sent: the answer is the plain text', async () => {
  binary(EVENTS, ANSWER)
  /** @type {unknown[]} */
  const updates = []
  const result = await tools['craft_review']?.['execute']('id', {}, undefined, (/** @type {unknown} */ r) => updates.push(r), CTX)
  assert.deepEqual(updates, [])
  assert.equal(result.content[0].text, ANSWER)
})

test('a run with no result event is an error result, drawn as its text', async () => {
  process.env['CRAFT_BIN'] = path.join(os.tmpdir(), 'no-such-craft')
  const tool = tools['craft_review'] ?? {}
  const result = await tool['execute']('id', {}, undefined, undefined, { cwd: os.tmpdir(), hasUI: true })
  assert.equal(result.isError, true)
  assert.match(
    result.content[0].text,
    /^## Verdict\n\nINCOMPLETE — the craft review gave no answer \(exit 127\):\n\ncraft: CRAFT_BIN=.* is not an executable file$/,
  )
  assert.match(tool['renderResult'](result, { isPartial: false, expanded: false }, THEME).text, /^<dim>## Verdict/)
})

test("the triage's named arguments are `craft triage run`'s flags with the pi backend, a number as it prints; its plan titles the end", async () => {
  const argv = binary([{ type: 'phase', name: 'gather' }, PLAN], 'Plan: /r/plan.json')
  const tool = tools['craft_triage'] ?? {}
  /** @type {string[]} */
  const updates = []
  const params = { report: '/f.md', pr: 12, 'prior-decisions': "/it's priors.json", models: 'm', thinking: 'low', base: ' ' }
  const result = await tool['execute']('id', params, undefined, (/** @type {any} */ r) => updates.push(r.content[0].text), { ...CTX, hasUI: true })
  assert.deepEqual(argvOf(argv), [
    ...['triage', 'run', '--backend', 'pi', '--events', 'json'],
    ...['--report', '/f.md', '--pr', '12', '--prior-decisions', "/it's priors.json", '--models', 'm', '--thinking', 'low'],
  ])
  assert.deepEqual(updates, ['craft triage: gather — 0 running, 0 done'])
  assert.equal(result.content[0].text, 'Plan: /r/plan.json')
  assert.equal(result.isError, undefined)
  assert.equal(
    tool['renderResult'](result, { isPartial: false, expanded: false }, THEME).text,
    '<success>*craft triage: plan ready*\n<muted>Plan: /r/plan.json',
  )
  assert.equal(tool['renderResult'](result, { isPartial: true, expanded: false }, THEME).text, '<dim>craft triage: gather — 0 running, 0 done')
})

test("the audit's arguments are `craft audit run`'s flags: each path its own, the switches' false their --no-*, the recall's why in one word", async () => {
  const argv = binary([AUDITED], 'The audit is complete. Its verdict: Warning.')
  const params = { path: 'src "a b"', 'lens-agents': '6', dimensions: 'false', recall: false, 'prior-decisions': '/p.json', 'recall-degraded': 'store down' }
  const result = await tools['craft_audit']?.['execute']('id', params, undefined, undefined, CTX)
  assert.deepEqual(argvOf(argv), [
    ...['audit', 'run', '--backend', 'pi', '--events', 'json'],
    ...['--path', 'src', '--path', 'a b', '--lens-agents', '6', '--prior-decisions', '/p.json'],
    ...['--no-dimensions', '--no-recall', '--recall-degraded=store down'],
  ])
  assert.deepEqual(result.details, { kind: 'audit', progress: result.details.progress, summary: null, end: 'Warning' })
  assert.equal(
    tools['craft_audit']?.['renderResult'](result, { isPartial: false, expanded: false }, THEME).text.split('\n')[0],
    '<warning>*craft audit: Warning*',
  )
})

test('an audit that exited non-zero is headed INCOMPLETE; a stopped one is titled stopped, and its resume names the tool with the flags the run was driven with', async () => {
  binary([{ ...AUDITED, unread: { count: 4, file: '/r/unread.txt' }, exit_code: 1 }], 'The audit is INCOMPLETE.', 1)
  const left = await tools['craft_audit']?.['execute']('id', {}, undefined, undefined, CTX)
  assert.equal(left.details.end, 'INCOMPLETE')
  assert.match(left.content[0].text, /^⚠️ INCOMPLETE — `craft audit run` exited 1: this audit did not finish\.\n\nThe audit is INCOMPLETE\.$/)
  const resume = "Audit stopped: the usage limit.\n\nTo resume: `craft audit run --backend pi --run '/r' --thinking 'low'`."
  const argv = binary([{ ...AUDITED, verdict: null, stopped: { kind: 'usage_limit' }, exit_code: 1 }], resume, 1)
  const stopped = await tools['craft_audit']?.['execute']('id', { run: '/r' }, undefined, undefined, CTX)
  assert.equal(stopped.details.end, 'stopped')
  assert.match(
    stopped.content[0].text,
    /\n\nTo resume: the `craft_audit` tool again with `run` set to `\/r` and `thinking` set to `low`\.$/,
    'the resume named as the tool',
  )
  assert.deepEqual(argvOf(argv).slice(6), ['--run', '/r'])
})

test('an audit or a triage whose run another process held is titled busy and told to try again', async () => {
  const held = 'audit could not resume: another process holds the run in /r; nothing was taken, filed or marked — try again once that process lets the run go.'
  binary([{ ...AUDITED, verdict: null, report: null, exit_code: 75 }], held, 75)
  const audit = await tools['craft_audit']?.['execute']('id', { run: '/r' }, undefined, undefined, CTX)
  assert.equal(audit.details.end, 'busy')
  assert.ok(
    audit.content[0].text.startsWith(
      "⚠️ BUSY — another process holds this audit's run: `craft audit run` exited 75 because its step could not take the run; try again",
    ),
    audit.content[0].text,
  )
  assert.equal(tools['craft_audit']?.['renderResult'](audit, { isPartial: false, expanded: false }, THEME).text.split('\n')[0], '<warning>*craft audit: busy*')
  binary([{ ...PLAN, plan_file: null, summary: null, exit_code: 75 }], held.replace('audit', 'triage'), 75)
  const triage = await tools['craft_triage']?.['execute']('id', { run: '/r' }, undefined, undefined, CTX)
  assert.equal(triage.details.end, 'busy')
})

test('a parameter the tool does not name, or a switch neither true nor false, is refused before the binary runs', async () => {
  const cases = /** @type {[string, Record<string, unknown>, RegExp][]} */ ([
    ['craft_audit', { bogus: 'x' }, /^`bogus` refused: no `craft audit run` argument of that name\. Nothing ran\.$/],
    ['craft_triage', { report: '/f.md', dimensions: 'false' }, /^`dimensions` refused: no `craft triage run` argument/],
    ['craft_audit', { dimensions: 'off' }, /^dimensions="off" refused: not "true" or "false"\. Nothing ran\.$/],
    ['craft_audit', { path: ['src'] }, /^`path` refused: not text\. Nothing ran\.$/],
    [
      'craft_audit',
      { recall: 'false', 'recall-degraded': ' ' },
      /^`recall-degraded` refused: blank; say why the recall failed, or leave it out\. Nothing ran\.$/,
    ],
    ['craft_review', { base: 'main' }, /^## Verdict\n\nINCOMPLETE — `base` refused: the review takes its flags in `args` alone\. Nothing ran\.$/],
    ['craft_review', { args: ['--base'] }, /^## Verdict\n\nINCOMPLETE — `args` refused: not one string of flags\. Nothing ran\.$/],
  ])
  for (const [name, params, said] of cases) {
    const argv = binary([AUDITED], 'ran')
    const result = await tools[name]?.['execute']('id', params, undefined, undefined, CTX)
    assert.equal(result.isError, true, name)
    assert.match(result.content[0].text, said)
    assert.equal(fs.existsSync(argv), false, `${name}: the binary never ran`)
  }
  const refused = await tools['craft_audit']?.['execute']('id', { bogus: 'x' }, undefined, undefined, CTX)
  assert.match(
    tools['craft_audit']?.['renderResult'](refused, { isPartial: false, expanded: false }, THEME).text,
    /^<warning>\*craft audit: INCOMPLETE\*\n<muted>`bogus` refused/,
  )
})

test('findings past eight fold into a count unless expanded', () => {
  const findings = Array.from({ length: 10 }, (_, i) => `- f${i}`)
  const folded = summaryLines({ verdict: 'Approve', report: null, run: null, findings }, false, THEME)
  assert.equal(folded.length, 10)
  assert.equal(folded.at(-1), '<dim>… 2 more')
  assert.equal(summaryLines({ verdict: 'Approve', report: null, run: null, findings }, true, THEME).length, 11)
  assert.deepEqual(summaryLines({ verdict: 'Approve', report: null, run: null, findings: [] }, false, THEME), ['<success>*Approve*', '<muted>No findings.'])
})
