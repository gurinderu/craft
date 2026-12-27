// The tools the plugin registers: the review runs the craft binary through bin/craft (here onto a fake binary named
// by CRAFT_BIN) on the caller's model, its tasks child sessions of the caller on both lines, as the triage's and the
// audit's do (triage-findings.test.mjs, audit.test.mjs).
import { afterEach, test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { writeExecutable } from '../../shared/write-executable.mjs'
import { TOOLS, withoutContent } from './tools.ts'

/** @param {import('./host.ts').ModelRef} [model] @returns {import('./host.ts').Host & { asked: import('./host.ts').ChildRequest[] }} */
function fakeHost(model) {
  /** @type {import('./host.ts').ChildRequest[]} */
  const asked = []
  return {
    asked,
    directory: os.tmpdir(),
    worktree: os.tmpdir(),
    sh: () => Promise.resolve(''),
    callerModel: () => Promise.resolve(model),
    agents: () => Promise.resolve(['review-task']),
    runChild: req => {
      asked.push(req)
      return Promise.resolve('done')
    },
  }
}

const saved = { bin: process.env['CRAFT_BIN'], models: process.env['CRAFT_OPENCODE_MODELS'] }
afterEach(() => {
  if (saved.bin === undefined) delete process.env['CRAFT_BIN']
  else process.env['CRAFT_BIN'] = saved.bin
  if (saved.models === undefined) delete process.env['CRAFT_OPENCODE_MODELS']
  else process.env['CRAFT_OPENCODE_MODELS'] = saved.models
})

/** A fake binary that keeps its argv beside itself and prints a run's events and answer. @returns {string} its argv file */
function fakeBinary() {
  const bin = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-oc-')), 'craft')
  const round = JSON.stringify({ type: 'round', round: 1, phase: 'lenses', tasks: 1 })
  const result = JSON.stringify({ type: 'result', verdict: 'Approve', report: '/r/report.md', run: '/r', findings: 0, exit_code: 0 })
  writeExecutable(
    bin,
    `#!/bin/sh\nif [ "$1" = init ]; then printf '{"exists":true}\\n'; exit 0; fi\necho "$*" > "$(dirname "$0")/argv"\necho '${round}' >&2\necho '${result}' >&2\nprintf '## Verdict\\n\\n✅ Approve\\n'\n`,
  )
  process.env['CRAFT_BIN'] = bin
  return path.join(path.dirname(bin), 'argv')
}

test('a missing profile asks before review, and the user can continue without one', async () => {
  const argv = fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  writeExecutable(
    bin,
    `#!/bin/sh\nif [ "$1" = init ]; then printf '{"exists":false}\\n'; exit 0; fi\necho "$*" > "$(dirname "$0")/argv"\nprintf '## Verdict\\n\\nApprove\\n'\n`,
  )
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const asked = await review.run(fakeHost(), {}, {})
  assert.match(typeof asked === 'string' ? asked : asked.output, /No review profile exists/)
  assert.equal(fs.existsSync(argv), false)
  await review.run(fakeHost(), { args: '--without-profile --base main' }, {})
  assert.equal(fs.readFileSync(argv, 'utf8').trim(), 'review run --backend opencode --events json --delegate --base main --agents review-task')
})

test('the agents are checked before the profile: a host without review-task is refused, its profile never asked', async () => {
  fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  const asked = path.join(path.dirname(bin), 'asked')
  writeExecutable(bin, `#!/bin/sh\necho "$1" > '${asked}'\nprintf '{"exists":false}\\n'\n`)
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const answer = await review.run({ ...fakeHost(), agents: () => Promise.resolve(['build']) }, {}, {})
  assert.ok(typeof answer === 'object')
  assert.equal(answer.title, 'craft review: INCOMPLETE')
  assert.equal(fs.existsSync(asked), false, 'craft init never ran')
})

test('a profile check error does not look like a missing profile', async () => {
  fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  writeExecutable(bin, '#!/bin/sh\necho broken >&2\nexit 1\n')
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const answer = await review.run(fakeHost(), {}, {})
  assert.match(typeof answer === 'string' ? answer : answer.output, /profile could not be checked/)
})

test('an aborted preflight does not start the review', async () => {
  const argv = fakeBinary()
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const controller = new AbortController()
  controller.abort()
  const answer = await review.run(fakeHost(), {}, { signal: controller.signal })
  assert.match(typeof answer === 'string' ? answer : answer.output, /profile could not be checked/)
  assert.equal(fs.existsSync(argv), false)
})

test.skipIf(process.platform === 'win32')('cancelling a running preflight stops its child processes', async () => {
  const argv = fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  const started = path.join(path.dirname(bin), 'started')
  const late = path.join(path.dirname(bin), 'late')
  writeExecutable(bin, `#!/bin/sh\necho ready > '${started}'\nsleep 0.3\necho late > '${late}'\n`)
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const controller = new AbortController()
  const running = review.run(fakeHost(), {}, { signal: controller.signal })
  for (let i = 0; i < 100 && !fs.existsSync(started); i++) await new Promise(resolve => setTimeout(resolve, 10))
  assert.ok(fs.existsSync(started))
  controller.abort()
  await running
  await new Promise(resolve => setTimeout(resolve, 400))
  assert.equal(fs.existsSync(late), false)
  assert.equal(fs.existsSync(argv), false)
})

test('the profile prompt names the repository selected with --cwd', async () => {
  fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  writeExecutable(bin, '#!/bin/sh\nprintf \'{"exists":false}\\n\'\n')
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const answer = await review.run(fakeHost(), { args: '--cwd /tmp' }, {})
  assert.match(typeof answer === 'string' ? answer : answer.output, /No review profile exists for \/tmp\./)
})

test("the review runs the binary with the opencode backend on the caller's model, its progress the title, its answer titled", async () => {
  const argv = fakeBinary()
  const review = TOOLS.find(t => t.name === 'review')
  /** @type {string[]} */
  const titles = []
  const answer = await review?.run(
    fakeHost({ providerID: 'p', modelID: 'm' }),
    { args: '--base main' },
    { sessionID: 'ses_caller', progress: t => titles.push(t) },
  )
  assert.equal(fs.readFileSync(argv, 'utf8').trim(), 'review run --backend opencode --events json --delegate --base main --models p/m --agents review-task')
  assert.deepEqual(titles, ['craft review: lenses, round 1 — 0 running, 0 done'])
  assert.deepEqual(answer, { title: 'craft review: Approve', output: '## Verdict\n\n✅ Approve' })
})

/** A binary past its profile check that says `events` and then goes on until it is stopped, when it prints `answer`. @param {object[]} events @param {string} answer @param {object} [last] */
function stoppable(events, answer, last) {
  fakeBinary()
  const lines = (/** @type {object[]} */ es) => es.map(e => `echo '${JSON.stringify(e)}' >&2`).join('\n')
  writeExecutable(
    process.env['CRAFT_BIN'] ?? '',
    `#!/bin/sh\nif [ "$1" = init ]; then printf '{"exists":true}\\n'; exit 0; fi\nend() {\n${lines(last ? [last] : [])}\n:\nprintf '%s' '${answer}'\nexit 143\n}\ntrap end TERM\n${lines(events)}\nwhile :; do sleep 0.05; done\n`,
  )
}

const NAMED = { type: 'run_identified', run: '/r/run-1', repo: null }
const phase = (/** @type {string} */ name) => ({ type: 'phase', name })

/** What a call hears of a run stopped once its directory is named, and its answer. @param {string} tool @param {Record<string, string>} args */
async function heardOf(tool, args) {
  /** @type {string[]} */
  const heard = []
  const stop = new AbortController()
  const answer = await TOOLS.find(t => t.name === tool)?.run(fakeHost(), args, {
    sessionID: 'ses',
    signal: new AbortController().signal,
    stop: stop.signal,
    progress: line => heard.push(line),
    begun: () => heard.push('begun'),
    answered: said => heard.push(said),
    identified: dir => {
      heard.push(dir)
      stop.abort()
    },
  })
  return { heard, answer }
}

test('the call hears that the run has begun once the binary went past what it can refuse, then its directory; a stop ends the binary and its answer still comes', async () => {
  stoppable([phase('start'), phase('prepare'), NAMED], 'stopped')
  const { heard, answer } = await heardOf('review', {})
  assert.deepEqual(heard, [
    'craft review: start — 0 running, 0 done',
    'begun',
    'craft review: prepare — 0 running, 0 done',
    '/r/run-1',
    'begun',
    'craft review: prepare — 0 running, 0 done',
    'cut',
  ])
  assert.deepEqual(answer, { title: 'craft review: INCOMPLETE', output: 'stopped' })
})

test('a run that finished before the stop reached it says so, its answer and title those of any finished run', async () => {
  const last = { stopped: null, run: '/r/run-1', finished: true, exit_code: 143 }
  stoppable([phase('start'), NAMED], 'The plan is /r/plan.json.', { type: 'triage_result', plan_file: '/r/plan.json', summary: 's', ...last })
  const plan = await heardOf('triage-findings', { report: '/f.md' })
  assert.equal(plan.heard.at(-1), 'finished')
  assert.deepEqual(plan.answer, { title: 'craft triage: plan ready', output: 'The plan is /r/plan.json.' })
  // Killed, or silent: nothing of the binary's own.
  stoppable([phase('start'), NAMED], '')
  assert.equal((await heardOf('triage-findings', { report: '/f.md' })).heard.at(-1), 'nothing')
})

test("whether a cut run's answer says how to go on is the binary's last event's to say, and taken so where that event was lost", async () => {
  const last = { type: 'result', verdict: 'Warning (INCOMPLETE)', report: null, run: '/r/run-1', findings: 0, finished: false, exit_code: 143 }
  /** @type {[string, object | undefined, string][]} */
  const cases = [
    ['it says so', { ...last, says_next: true }, 'cut'],
    ['it names no way', { ...last, says_next: false }, 'ended'],
    ['no last event', undefined, 'cut'],
  ]
  for (const [name, event, said] of cases) {
    stoppable([phase('start'), NAMED], 'its answer', event)
    assert.equal((await heardOf('review', {})).heard.at(-1), said, name)
  }
  // No answer at all is none, whatever the event says.
  stoppable([phase('start'), NAMED], '', { ...last, says_next: true })
  assert.equal((await heardOf('review', {})).heard.at(-1), 'nothing')
})

test('a stop during the profile check starts no review', async () => {
  const argv = fakeBinary()
  const stop = new AbortController()
  stop.abort()
  const answer = await TOOLS.find(t => t.name === 'review')?.run(fakeHost(), {}, { signal: new AbortController().signal, stop: stop.signal })
  assert.match(typeof answer === 'object' ? answer.output : '', /profile could not be checked/)
  assert.equal(fs.existsSync(argv), false)
})

test('a review whose run another process held is titled busy, not INCOMPLETE, its verdict block said as it is', async () => {
  fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  const result = JSON.stringify({ type: 'result', verdict: null, report: null, run: '/r', findings: 0, exit_code: 75 })
  writeExecutable(
    bin,
    `#!/bin/sh\nif [ "$1" = init ]; then printf '{"exists":true}\\n'; exit 0; fi\necho '${result}' >&2\nprintf '## Verdict\\n\\n⚠️ INCOMPLETE — review could not resume: another process holds the run in /r\\n'\nexit 75\n`,
  )
  const review = TOOLS.find(t => t.name === 'review')
  const answer = await review?.run(fakeHost(), { args: '--run /r' }, {})
  assert.ok(typeof answer === 'object')
  assert.equal(answer.title, 'craft review: busy')
  assert.match(answer.output, /^## Verdict\n\n⚠️ INCOMPLETE — review could not resume: another process holds the run in \/r$/)
})

test("the session's recalled records reach the binary as --prior-decisions, its own recall off with --no-recall", async () => {
  const argv = fakeBinary()
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  await review.run(fakeHost(), { args: '--prior-decisions /tmp/records.json --no-recall' }, {})
  assert.equal(
    fs.readFileSync(argv, 'utf8').trim(),
    'review run --backend opencode --events json --delegate --prior-decisions /tmp/records.json --no-recall --agents review-task',
  )
  assert.match(review.description, /--prior-decisions <file>/)
})

test('a recall that failed is named to the binary whole, as --recall-degraded beside --no-recall', async () => {
  fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  const words = path.join(path.dirname(bin), 'words')
  writeExecutable(
    bin,
    `#!/bin/sh\nif [ "$1" = init ]; then printf '{"exists":true}\\n'; exit 0; fi\nfor a in "$@"; do printf '%s\\n' "$a"; done > '${words}'\nprintf '## Verdict\\n\\nApprove\\n'\n`,
  )
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  await review.run(fakeHost(), { args: "--prior-decisions /tmp/records.json --no-recall '--recall-degraded=iskron_search refused: q required'" }, {})
  const argv = fs.readFileSync(words, 'utf8').trimEnd().split('\n')
  assert.ok(argv.includes('--recall-degraded=iskron_search refused: q required'), argv.join(' | '))
  assert.ok(argv.includes('--no-recall'), argv.join(' | '))
})

test("the review's description says the run recalls on memory-recall, when flags add to it, and the refusal without the agent", () => {
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const d = review.description
  assert.match(
    d,
    /an MCP store the project pins \(`CRAFT_MEMORY` or the `craft-memory:` line\) the run recalls itself, on craft's `memory-recall` agent, which is offered this session's memory-store tools whose names read \(search, look, list, get, read, recall\); a backend that is not MCP \(harness, repo files or none\) it recalls for itself as before: in both cases pass no memory flags\./,
  )
  assert.match(d, /Pass `--prior-decisions <file>` \(a JSON list of records in the `priorDecisions` shape\) only to add records the store may not hold yet/)
  assert.match(d, /`--recall-degraded=<why>`, quoted as one word, e\.g\. `'--recall-degraded=iskron_search refused'`, when that recall failed or was cut short/)
  assert.match(
    d,
    /lacks the `memory-recall` agent and the project pins an MCP store .* the run refuses to start unless given `--prior-decisions <file>` or `--no-recall`\./,
  )
  assert.match(
    d,
    /An MCP store found by capability and not pinned is out of the run's own agents' reach: recall with the `memory` skill and pass what you recalled .* with `--no-recall --prior-decisions <file>`/,
  )
  assert.match(d, /On a resume \(`--run <dir>`\) pass no memory flags\./)
})

test("the audit's description says the run recalls on memory-recall, in its arguments' names", () => {
  const audit = TOOLS.find(t => t.name === 'audit')
  assert.ok(audit)
  const d = audit.description
  assert.match(
    d,
    /an MCP store the project pins \(`CRAFT_MEMORY` or the `craft-memory:` line\) the run recalls itself, on craft's `memory-recall` agent, which is offered this session's memory-store tools whose names read \(search, look, list, get, read, recall\); a backend that is not MCP \(harness, repo files or none\) it recalls for itself as before: in both cases pass no memory arguments\./,
  )
  assert.match(d, /Pass `prior-decisions` \(a JSON file, never `-`: a list of records in the `priorDecisions` shape\) only to add records/)
  assert.match(d, /`recall` "false" beside it only when you already recalled in this session, and `recall-degraded` \(why, in a few words\)/)
  assert.match(d, /the run refuses to start unless given `prior-decisions` or `recall` "false"\./)
  assert.match(d, /An MCP store found by capability and not pinned is out of the run's own agents' reach/)
  assert.match(d, /On a resume \(`run`\) pass no memory arguments\./)
})

test("flags that name the models keep them, and a call with no session runs on opencode's own model", async () => {
  const argv = fakeBinary()
  const review = TOOLS.find(t => t.name === 'review')
  await review?.run(fakeHost({ providerID: 'p', modelID: 'm' }), { args: '--models=a/b' }, { sessionID: 'ses_caller' })
  assert.equal(fs.readFileSync(argv, 'utf8').trim(), 'review run --backend opencode --events json --delegate --models=a/b --agents review-task')
  await review?.run(fakeHost({ providerID: 'p', modelID: 'm' }), {}, {})
  assert.equal(fs.readFileSync(argv, 'utf8').trim(), 'review run --backend opencode --events json --delegate --agents review-task')
})

test('CRAFT_OPENCODE_MODELS keeps the session model off the flags: the binary maps the tiers from it', async () => {
  const argv = fakeBinary()
  process.env['CRAFT_OPENCODE_MODELS'] = 'a/b'
  const review = TOOLS.find(t => t.name === 'review')
  await review?.run(fakeHost({ providerID: 'p', modelID: 'm' }), { args: '--base main' }, { sessionID: 'ses_caller' })
  assert.equal(fs.readFileSync(argv, 'utf8').trim(), 'review run --backend opencode --events json --delegate --base main --agents review-task')
})

test('the plugin offers the review beside the triage and the audit', () => {
  assert.deepEqual(
    TOOLS.map(t => t.name),
    ['triage-findings', 'audit', 'review'],
  )
})

test('when the registration failed, each tool says why and runs nothing', async () => {
  const argv = fakeBinary()
  const tools = withoutContent(TOOLS, 'no skill editor')
  for (const name of ['review', 'triage-findings', 'audit']) {
    const spec = tools.find(t => t.name === name)
    assert.ok(spec)
    assert.match(spec.description, /could not register its agents, commands and skills on this OpenCode \(no skill editor\)/)
    const answer = await spec.run(fakeHost(), { report: '/f.md' }, {})
    assert.ok(typeof answer === 'string')
    assert.match(answer, /^⚠️ INCOMPLETE — craft could not register its agents, commands and skills on this OpenCode: no skill editor\./)
    assert.match(answer, /runs every task on craft's `review-task` agent, which is not there\. Nothing ran\.$/)
    assert.doesNotMatch(answer, /plugin add/)
  }
  assert.equal(fs.existsSync(argv), false, 'the binary never ran')
})

/** A fake binary that, given --delegate, hands out one task and keeps the reply it reads. @returns {string} its argv file */
function delegatingBinary() {
  const argv = fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  const task = JSON.stringify({ type: 'task', key: 1, id: 't1', label: 'lens a', agent: 'review-task', model: null, cwd: '/wt', prompt: 'go' })
  writeExecutable(
    bin,
    `#!/bin/sh\nif [ "$1" = init ]; then printf '{"exists":true}\\n'; exit 0; fi\necho "$*" > "$(dirname "$0")/argv"\nif [ -n "$(echo "$*" | grep -e --delegate)" ]; then echo '${task}' >&2; read -r line; printf '%s\\n' "$line" > "$(dirname "$0")/reply"; fi\nprintf '## Verdict\\n\\nApprove\\n'\n`,
  )
  return argv
}

/** A host that lists `agents` and records the caller on `model`. @param {string[]} agents @param {import('./host.ts').ModelRef} [model] */
const listing = (agents, model) => ({ ...fakeHost(model), agents: () => Promise.resolve(agents) })

test('the review hands the binary the agents listed and runs each task as a child session of the caller', async () => {
  const line = 'the review'
  const argv = delegatingBinary()
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  assert.match(review.description, /each task runs as a child session of this session/, line)
  assert.doesNotMatch(review.description, /opencode run` on/, line)
  const host = listing(['build', 'review-task'], { providerID: 'p', modelID: 'm', variant: 'medium' })
  await review.run(host, { args: '--base main' }, { sessionID: 'ses_caller' })
  assert.equal(
    fs.readFileSync(argv, 'utf8').trim(),
    'review run --backend opencode --events json --delegate --base main --models p/m#medium --agents build,review-task',
    `${line}: the caller's model goes to the binary with its non-inflated variant`,
  )
  const [child] = host.asked
  assert.ok(child, line)
  assert.equal(child.parentID, 'ses_caller', line)
  assert.equal(child.agent, 'review-task', line)
  assert.match(child.prompt, /^WORKING DIRECTORY: this task reviews the repository at the absolute path "\/wt"/, line)
  assert.deepEqual(child.model, { providerID: 'p', modelID: 'm', variant: 'medium' }, `${line}: a task naming no model runs on the caller's`)
  assert.equal(fs.readFileSync(path.join(path.dirname(argv), 'reply'), 'utf8').trim(), JSON.stringify({ key: 1, text: 'done' }), line)
})

test('a Claude Opus #high caller derives tiered --models from verified provider siblings without #high; explicit --models or env wins verbatim', async () => {
  const argv = delegatingBinary()
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const available = [
    { providerID: 'meridian', modelID: 'claude-opus-5-5' },
    { providerID: 'meridian', modelID: 'claude-sonnet-5-5' },
    { providerID: 'meridian', modelID: 'claude-haiku-5-5' },
  ]
  const opusHost = {
    ...listing(['review-task'], { providerID: 'meridian', modelID: 'claude-opus-5-5', variant: 'high' }),
    models: () => Promise.resolve(available),
  }
  await review.run(opusHost, { args: '--base main' }, { sessionID: 'ses_caller' })
  assert.equal(
    fs.readFileSync(argv, 'utf8').trim(),
    'review run --backend opencode --events json --delegate --base main --models opus=meridian/claude-opus-5-5,sonnet=meridian/claude-sonnet-5-5,haiku=meridian/claude-haiku-5-5 --agents review-task',
  )
  assert.deepEqual(opusHost.asked[0]?.model, { providerID: 'meridian', modelID: 'claude-opus-5-5' }, 'inflated #high is stripped from fallback too')

  // Non-Claude caller with #high strips #high and never invents sibling tiers.
  const gptHost = {
    ...listing(['review-task'], { providerID: 'openai', modelID: 'gpt-6', variant: 'high' }),
    models: () => Promise.resolve(available),
  }
  await review.run(gptHost, { args: '--base main' }, { sessionID: 'ses_caller' })
  assert.equal(
    fs.readFileSync(argv, 'utf8').trim(),
    'review run --backend opencode --events json --delegate --base main --models openai/gpt-6 --agents review-task',
  )

  // Explicit --models preserves #high verbatim and skips model listing.
  let listed = 0
  const explicitHost = {
    ...opusHost,
    models: () => {
      listed++
      return Promise.resolve(available)
    },
  }
  await review.run(explicitHost, { args: '--models meridian/claude-opus-5-5#high' }, { sessionID: 'ses_caller' })
  assert.equal(
    fs.readFileSync(argv, 'utf8').trim(),
    'review run --backend opencode --events json --delegate --models meridian/claude-opus-5-5#high --agents review-task',
  )
  assert.equal(listed, 0)

  // Explicit CRAFT_OPENCODE_MODELS keeps caller derivation off the flags too.
  process.env['CRAFT_OPENCODE_MODELS'] = 'meridian/claude-opus-5-5#high'
  await review.run(explicitHost, { args: '--base main' }, { sessionID: 'ses_caller' })
  assert.equal(fs.readFileSync(argv, 'utf8').trim(), 'review run --backend opencode --events json --delegate --base main --agents review-task')
  assert.equal(listed, 0)

  // Whitespace-only CRAFT_OPENCODE_MODELS is treated as unset, matching models.rs and turn-budget.ts.
  process.env['CRAFT_OPENCODE_MODELS'] = '   '
  await review.run(explicitHost, { args: '--base main' }, { sessionID: 'ses_caller' })
  assert.equal(
    fs.readFileSync(argv, 'utf8').trim(),
    'review run --backend opencode --events json --delegate --base main --models opus=meridian/claude-opus-5-5,sonnet=meridian/claude-sonnet-5-5,haiku=meridian/claude-haiku-5-5 --agents review-task',
  )
  assert.equal(listed, 1)

  // A failing host.models() never breaks the run; falls back safely to caller without #high.
  delete process.env['CRAFT_OPENCODE_MODELS']
  const brokenModels = { ...opusHost, models: () => Promise.reject(new Error('model list down')) }
  await review.run(brokenModels, { args: '--base main' }, { sessionID: 'ses_caller' })
  assert.equal(
    fs.readFileSync(argv, 'utf8').trim(),
    'review run --backend opencode --events json --delegate --base main --models meridian/claude-opus-5-5 --agents review-task',
  )
})

test('the review refuses before anything runs when the agents cannot be listed or lack review-task', async () => {
  const argv = fakeBinary()
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const refusedBy = async (/** @type {import('./host.ts').Host} */ host) => {
    fs.rmSync(argv, { force: true })
    const answer = await review.run(host, {}, { sessionID: 'ses_caller' })
    assert.equal(fs.existsSync(argv), false, 'the binary never ran')
    assert.ok(typeof answer === 'object')
    assert.equal(answer.title, 'craft review: INCOMPLETE')
    return answer.output
  }
  assert.match(await refusedBy(listing(['build'])), /no `review-task` agent, which every review task runs on read-only\. .*Nothing ran\.$/)
  assert.match(
    await refusedBy({ ...fakeHost(), agents: () => Promise.reject(new Error('agent editor gone')) }),
    /could not list this OpenCode's agents \(agent editor gone\).*Nothing ran\.$/,
  )
  const unlisting = fakeHost()
  delete unlisting.agents
  assert.match(await refusedBy(unlisting), /cannot list this OpenCode's agents/)
  await review.run(listing(['review-task']), {}, { sessionID: 'ses_caller' })
  assert.equal(fs.existsSync(argv), true, 'with review-task listed, it runs')
})

test("a caller whose model cannot be read is said in the answer; the review runs on OpenCode's default", async () => {
  const argv = fakeBinary()
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const host = { ...fakeHost(), callerModel: () => Promise.reject(new Error('session gone')) }
  const answer = await review.run(host, { args: '--base main' }, { sessionID: 'ses_caller' })
  assert.equal(fs.readFileSync(argv, 'utf8').trim(), 'review run --backend opencode --events json --delegate --base main --agents review-task')
  assert.ok(typeof answer === 'object')
  assert.match(
    answer.output,
    /Note: the calling session's model could not be read \(session gone\); a task the flags or CRAFT_OPENCODE_MODELS named no model for ran on whatever model OpenCode gives a child session with none\.$/,
  )
})

test("the review's --concurrency caps its children", async () => {
  fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  const task = (/** @type {number} */ key) =>
    JSON.stringify({ type: 'task', key, id: `t${key}`, label: `l${key}`, agent: 'review-task', model: null, cwd: '/wt', prompt: 'go' })
  writeExecutable(
    bin,
    `#!/bin/sh\nif [ "$1" = init ]; then printf '{"exists":true}\\n'; exit 0; fi\necho '${task(1)}' >&2\necho '${task(2)}' >&2\nread -r a; read -r b\nprintf '## Verdict\\n\\nApprove\\n'\n`,
  )
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const most = async (/** @type {string} */ args) => {
    let live = 0
    let peak = 0
    const host = {
      ...listing(['review-task']),
      runChild: async () => {
        peak = Math.max(peak, ++live)
        await new Promise(resolve => setTimeout(resolve, 30))
        live--
        return 'ok'
      },
    }
    await review.run(host, { args }, { sessionID: 'ses_caller' })
    return peak
  }
  assert.equal(await most('--concurrency 1'), 1)
  assert.equal(await most(''), 2, 'without the flag both run at once')
})
