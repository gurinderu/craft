// The tools the plugin registers: the review runs the craft binary through bin/craft (here onto a fake binary named
// by CRAFT_BIN) on the caller's model, its tasks child sessions of the caller on both lines, as the triage's and the
// audit's do (triage-findings.test.mjs, audit.test.mjs), and the Rust audit nests its children under the caller.
import { afterEach, test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { writeExecutable } from '../../shared/write-executable.mjs'
import { TOOLS, nestedUnder, onV2, withoutContent } from './tools.ts'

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

test("the review's description carries each branch of the memory rule", () => {
  const review = TOOLS.find(t => t.name === 'review')
  assert.ok(review)
  const d = review.description
  assert.match(d, /If its memory backend is an MCP store — pinned by `CRAFT_MEMORY` or the `craft-memory:` line, or found by capability —/)
  assert.match(
    d,
    /so always pass `--no-recall`, write what you recalled \(possibly an empty list, in the `priorDecisions` shape\) to a file and pass `--prior-decisions <file>`/,
  )
  assert.match(
    d,
    /if that recall failed or was cut short, also pass `--recall-degraded=<why>`, quoted as one word, e\.g\. `'--recall-degraded=iskron_search refused'`/,
  )
  assert.match(d, /If the backend is not MCP \(harness, repo files or none\), pass no memory flags: the run recalls for itself\./)
  assert.match(d, /On a resume \(`--run <dir>`\) pass no memory flags\./)
})

test("the audit's description carries each branch of the memory rule in its arguments' names", () => {
  const audit = TOOLS.find(t => t.name === 'audit')
  assert.ok(audit)
  const d = audit.description
  assert.match(d, /If its memory backend is an MCP store — pinned by `CRAFT_MEMORY` or the `craft-memory:` line, or found by capability —/)
  assert.match(
    d,
    /so always pass `recall` "false", write what you recalled \(possibly an empty list, in the `priorDecisions` shape\) to a JSON file and pass it as `prior-decisions` \(never `-`\)/,
  )
  assert.match(d, /if that recall failed or was cut short, also pass `recall-degraded` \(why, in a few words\)/)
  assert.match(d, /If the backend is not MCP \(harness, repo files or none\), pass no memory arguments: the run recalls for itself\./)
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

test('the plugin offers the review beside the Rust audit, the triage and the audit', () => {
  assert.deepEqual(
    TOOLS.map(t => t.name),
    ['rust-audit', 'triage-findings', 'audit', 'review'],
  )
})

test('the Rust audit nests its children under the caller too, and keeps the rest of the host', async () => {
  const host = fakeHost()
  const nested = nestedUnder(host, 'ses_caller')
  await nested.runChild({ title: 't', agent: 'rust-reviewer', prompt: 'x' })
  assert.equal(host.asked[0]?.parentID, 'ses_caller')
  assert.equal(nested.directory, os.tmpdir())
  assert.equal(nestedUnder(host, undefined), host, 'no caller: the host as it is')
})

test('when the registration failed, each tool on the binary says why and runs nothing; the Rust audit stays', async () => {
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
  assert.deepEqual(
    tools.filter(t => t.name === 'rust-audit'),
    TOOLS.filter(t => t.name === 'rust-audit'),
  )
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

test('on both lines the review hands the binary the agents listed and runs each task as a child session of the caller', async () => {
  /** @type {[string, readonly import('./host.ts').ToolSpec[]][]} */
  const lines = [
    ['1.x', TOOLS],
    ['2.x', onV2(TOOLS)],
  ]
  for (const [line, tools] of lines) {
    const argv = delegatingBinary()
    const review = tools.find(t => t.name === 'review')
    assert.ok(review)
    assert.match(review.description, /each task runs as a child session of this session/, line)
    assert.doesNotMatch(review.description, /opencode run` on/, line)
    const host = listing(['build', 'review-task'], { providerID: 'p', modelID: 'm', variant: 'high' })
    await review.run(host, { args: '--base main' }, { sessionID: 'ses_caller' })
    assert.equal(
      fs.readFileSync(argv, 'utf8').trim(),
      'review run --backend opencode --events json --delegate --base main --models p/m#high --agents build,review-task',
      `${line}: the caller's model goes to the binary with its variant`,
    )
    const [child] = host.asked
    assert.ok(child, line)
    assert.equal(child.parentID, 'ses_caller', line)
    assert.equal(child.agent, 'review-task', line)
    assert.match(child.prompt, /^WORKING DIRECTORY: this task reviews the repository at the absolute path "\/wt"/, line)
    assert.deepEqual(child.model, { providerID: 'p', modelID: 'm', variant: 'high' }, `${line}: a task naming no model runs on the caller's`)
    assert.equal(fs.readFileSync(path.join(path.dirname(argv), 'reply'), 'utf8').trim(), JSON.stringify({ key: 1, text: 'done' }), line)
  }
})

test('on both lines the review refuses before anything runs when the agents cannot be listed or lack review-task', async () => {
  for (const tools of [TOOLS, onV2(TOOLS)]) await refusesWithoutAgents(tools)
})

/** @param {readonly import('./host.ts').ToolSpec[]} tools */
async function refusesWithoutAgents(tools) {
  const argv = fakeBinary()
  const review = tools.find(t => t.name === 'review')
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
}

test('on 2.x the Rust audit alone says it is not yet enabled, and why; the tools on the binary stay as on 1.x', async () => {
  const v2 = onV2(TOOLS)
  const refused = v2.filter(t => t.run !== TOOLS.find(o => o.name === t.name)?.run)
  assert.deepEqual(
    refused.map(t => t.name),
    ['rust-audit'],
  )
  const answer = await refused[0]?.run(fakeHost(), {}, {})
  assert.ok(typeof answer === 'string')
  assert.match(
    answer,
    /`rust-audit` is not yet enabled in OpenCode 2\.x: .*it does not run on the child-session reader `\/craft-review`, `\/audit` and `\/triage-findings` use/,
  )
  assert.doesNotMatch(answer, /opencode run/)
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

test("on 2.x the review's --concurrency caps its children too", async () => {
  fakeBinary()
  const bin = process.env['CRAFT_BIN']
  assert.ok(bin)
  const task = (/** @type {number} */ key) =>
    JSON.stringify({ type: 'task', key, id: `t${key}`, label: `l${key}`, agent: 'review-task', model: null, cwd: '/wt', prompt: 'go' })
  writeExecutable(
    bin,
    `#!/bin/sh\nif [ "$1" = init ]; then printf '{"exists":true}\\n'; exit 0; fi\necho '${task(1)}' >&2\necho '${task(2)}' >&2\nread -r a; read -r b\nprintf '## Verdict\\n\\nApprove\\n'\n`,
  )
  const review = onV2(TOOLS).find(t => t.name === 'review')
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
