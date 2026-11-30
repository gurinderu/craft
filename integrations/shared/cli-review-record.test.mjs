// What a review run's driver does with the binary's steps (integrations/shared/cli-review-steps.mjs,
// integrations/shared/cli-review-record.mjs): the engine runs in the harness with the binary's steps scripted; the
// binary files the run itself (cli/crates/craft-store), so what is asserted here is what reaches the binary's start,
// what the answer says, and whether the driver has the binary file an INCOMPLETE record — never a second one beside the
// binary's own.
import { afterAll, test } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { runEngine } from './engine-harness.mjs'
import { filedUnfinished } from './engine-harness.mjs'

/** The first line under an answer's `## Verdict` heading, null when it has none. @param {unknown} report */
const verdictLine = report => /^## Verdict[ \t]*\n+[ \t]*(\S.*)$/m.exec(String(report ?? ''))?.[1]?.trim() ?? null

/** @type {string[]} */
const made = []
afterAll(() => {
  for (const dir of made) fs.rmSync(dir, { recursive: true, force: true })
})

/** @param {string} prefix @returns {string} */
function tmp(prefix) {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), prefix)))
  made.push(dir)
  return dir
}

/** @param {string[]} args @param {string} cwd @returns {string} */
function git(args, cwd) {
  const r = spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', '-c', 'commit.gpgsign=false', ...args], { cwd, encoding: 'utf8' })
  assert.equal(r.status, 0, r.stderr)
  return r.stdout.trim()
}

const FINDINGS = [
  { severity: 'High', file: 'src/lib.rs', line: 3, title: 'f returns 1 where 0 is claimed', ruleId: '', tier: 'confirmed' },
  { severity: 'Low', file: 'src/lib.rs', line: 1, title: 'naming', ruleId: '', tier: 'unverified' },
]

/** The record as the binary says it filed it. */
const FILED = { runDir: '', rejoin: false, lost: [], record: 'filed' }

/** The step the binary prints when its run is done. @param {string} run @param {string} head @param {Record<string, unknown>} [over] */
const doneStep = (run, head, over = {}) => ({
  run,
  done: true,
  report: `${run}/report.md`,
  verdict: 'Block',
  line: 'Block',
  head,
  base: 'origin/main',
  findings: FINDINGS,
  uncovered: ['app.py'],
  notRun: [],
  filing: FILED,
  ...over,
})
/** @param {string} run @param {string} head @param {Record<string, unknown>} [over] */
const finished = (run, head, over = {}) => ({ exitCode: 0, stderr: '', stdout: JSON.stringify(doneStep(run, head, over)) })

/** The start command the engine had a service agent run. @param {{ calls: { label: string, prompt: string }[] }} engine */
const startOf = engine => String(engine.calls.find(c => c.label === 'step:start')?.prompt)

/**
 * One review of a one-commit repository whose binary is done at once; `args` add to the engine's.
 * @param {{ args?: Record<string, unknown>, over?: Record<string, unknown> }} [o]
 */
async function cliRun({ args = {}, over = {} } = {}) {
  const repo = tmp('craft-cli-repo-')
  const runDir = tmp('craft-cli-run-')
  git(['init', '-q', '-b', 'feat/x'], repo)
  fs.writeFileSync(path.join(repo, 'lib.rs'), 'pub fn f() -> u8 { 1 }\n')
  git(['add', 'lib.rs'], repo)
  git(['commit', '-q', '-m', 'a'], repo)
  const first = git(['rev-parse', 'HEAD'], repo)
  const engine = await runEngine('review', {
    args: { repo, craftBin: '/opt/craft', ...args },
    script: { 'step:locate': { exitCode: 0, stdout: 'root=/opt/plugin\n', stderr: '' }, 'step:start': finished(runDir, first, over) },
  })
  return { repo, first, engine, runDir }
}

test('a finished review is filed by the binary alone: the driver has nothing filed', async () => {
  const { engine } = await cliRun()
  assert.deepEqual(
    engine.calls.map(c => c.label),
    ['step:locate', 'step:start'],
    'the binary filed it: no filing step',
  )
  assert.ok(!engine.logs.some(l => /telemetry/.test(l)), engine.logs.join('\n'))
})

test('the answer opens with a verdict block the report readers parse, naming why when nothing was reviewed', async () => {
  const red = await cliRun()
  assert.equal(verdictLine(red.engine.report), '⛔ Block')
  const why = '⚠️ INCOMPLETE — NOTHING WAS REVIEWED — none of the 1 changed file(s) match a supported language profile (this engine reviews Rust only)'
  const none = await cliRun({ over: { verdict: 'INCOMPLETE (no language profile)', line: why, findings: [], uncovered: ['main.py'] } })
  assert.equal(verdictLine(none.engine.report), why, "the binary's own line, not a bare INCOMPLETE")
  const partial =
    'Approve (PARTIAL COVERAGE) — 1 changed file(s) matched no language profile and were NOT reviewed (app.py): this verdict covers only the files the Rust profile reviewed'
  const some = await cliRun({ over: { verdict: 'Approve (PARTIAL COVERAGE)', line: partial, findings: [] } })
  assert.equal(verdictLine(some.engine.report), `⚠️ ${partial}`)
})

test("the caller's depth reaches `craft review start`; without one the binary's default stands", async () => {
  const light = await cliRun({ args: { depth: 'light' } })
  assert.match(startOf(light.engine), /review start --cwd '[^']+' --depth light --record-root '\/opt\/plugin' --record '[^']+' --paged$/m)
  const none = await cliRun()
  assert.doesNotMatch(startOf(none.engine), /--depth/)
})

test('a binary its fetch or its root check never got files nothing, whatever stopped it, and says so (realm @nick/craft, node #551)', async () => {
  const limited = await runEngine('review', { args: {}, script: { 'step:resolve': { limit: "You've hit your weekly limit" } } })
  const root = await runEngine('review', {
    args: { craftBin: '/opt/craft', craftRoot: '/plugin' },
    script: { 'step:root': { limit: "You've hit your weekly limit" } },
  })
  const fetch = await runEngine('review', {
    args: {},
    script: { 'step:resolve': { exitCode: 1, stdout: '', stderr: 'craft-bin: no released craft binary for freebsd/x64' } },
  })
  for (const run of [limited, root, fetch]) {
    assert.equal(filedUnfinished(run), null)
    assert.ok(run.report.includes('No run record was filed: the craft binary that files it was never got.'), run.report)
  }
})

test('a run the binary never started has its INCOMPLETE record filed by the binary, keyed to the repository given', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft', repo: '/work/repo' },
    script: {
      'step:start': { exitCode: 1, stdout: '', stderr: 'craft: no base' },
      'step:unfinished': { exitCode: 0, stdout: '{"filed":true,"lost":[]}', stderr: '' },
    },
  })
  const filed = filedUnfinished(run)
  assert.deepEqual([filed?.kind, filed?.['cwd'], filed?.['cause'], filed?.['run']], ['review', '/work/repo', 'start', undefined])
})

test('a record the binary could not file is said after the verdict block, which still parses, with how to file it again', async () => {
  const failed = { runDir: '/store/.partial/run-A', rejoin: false, lost: ['the run record — the store refused the write: boom'], record: 'failed' }
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft' },
    script: { 'step:locate': { exitCode: 0, stdout: 'root=/opt/plugin\n', stderr: '' }, 'step:start': finished('/tmp/run-x', 'abc1234', { filing: failed }) },
  })
  assert.equal(verdictLine(run.report), '⛔ Block')
  assert.match(run.report, /read that file for the findings \(run \/tmp\/run-x\)\.\n\n## Findings\n\n(- .*\n)+\n## ⚠️ Telemetry lost\n/)
  assert.match(run.report, /- the run record — the store refused the write: boom/)
  assert.match(run.report, /The run record can be filed again: the Workflow `craft:review run=\/tmp\/run-x`/)
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:locate', 'step:start'],
    'the driver files nothing in its place',
  )
})

test('a finished run whose binary reported no filing says its record is missing, never leaves it to be inferred', async () => {
  const run = await runEngine('review', {
    args: { craftBin: '/opt/craft' },
    script: { 'step:start': finished('/tmp/run-x', 'abc1234', { filing: undefined }) },
  })
  assert.match(run.report, /## ⚠️ Telemetry lost\n/)
  assert.match(run.report, /- the run record — the craft binary reported no telemetry write/)
})

test('fresh, delta and fullEvery reach `craft review start`; the binary picks the round to build on; a bad one runs nothing', async () => {
  const chained = await cliRun({ args: { fresh: true, fullEvery: 0 } })
  assert.match(startOf(chained.engine), /review start --cwd '[^']+' --fresh --full-every 0 --record-root '\/opt\/plugin' --record '[^']+' --paged$/m)
  // addressing-findings' re-review of the fix commits says it is a delta, so the binary never approves it.
  const delta = await cliRun({ args: { fresh: true, fullEvery: 0, delta: true } })
  assert.match(startOf(delta.engine), /review start --cwd '[^']+' --fresh --delta --full-every 0 --record-root/m)
  // develop's later rounds and addressing-findings' re-review run light: the depth reaches the binary beside the round flags.
  const lightRound = await cliRun({ args: { fullEvery: 0, depth: 'light' } })
  assert.match(startOf(lightRound.engine), /review start --cwd '[^']+' --depth light --full-every 0 --record-root/m)
  const lightDelta = await cliRun({ args: { fresh: true, fullEvery: 0, delta: true, depth: 'light', extraLenses: [] } })
  assert.match(startOf(lightDelta.engine), /review start --cwd '[^']+' --depth light --fresh --delta --full-every 0 --extra-lenses 'off' --record-root/m)
  const plain = await cliRun()
  assert.doesNotMatch(startOf(plain.engine), /--fresh|--delta|--full-every/)
  for (const bad of [{ fullEvery: -1 }, { fullEvery: 'often' }, { fresh: 'yes' }, { delta: 'yes' }]) {
    const run = await runEngine('review', { args: { craftBin: '/opt/craft', ...bad }, script: {} })
    assert.match(run.report, /^## Verdict\n\n⚠️ INCOMPLETE — review: (fullEvery|fresh|delta)=.* Nothing ran\.$/m, run.report)
    assert.deepEqual(run.calls, [])
  }
})

test("strict and the launcher's priorDecisions reach `craft review start`, the list on its stdin", async () => {
  const rejected = [{ kind: 'decision', title: "it's fine", body: 'line one\nline two', scope: 'src', commit: 'abc1234' }]
  const memory = { source: 'none', count: 0, why: 'no memory configured (backend none)', backend: 'none', passed: 1, added: 1 }
  const run = await cliRun({ args: { strict: true, priorDecisions: rejected }, over: { memory, strict: true } })
  const prompt = startOf(run.engine)
  assert.match(
    prompt,
    /review start --cwd '[^']+' --strict --record-root '\/opt\/plugin' --record '[^']+' --paged --prior-decisions - <<'CRAFT_PRIOR_DECISIONS'\n.*\nCRAFT_PRIOR_DECISIONS$/m,
  )
  assert.deepEqual(JSON.parse(String(/<<'CRAFT_PRIOR_DECISIONS'\n(.*)\n/.exec(prompt)?.[1])), rejected, 'the list reaches the binary whole, one line of JSON')
  const plain = await cliRun()
  assert.doesNotMatch(startOf(plain.engine), /--strict|--prior-decisions/)
  const bad = await runEngine('review', {
    args: { craftBin: '/opt/craft', strict: 'yes' },
    script: {},
  })
  assert.match(bad.report, /^## Verdict\n\n⚠️ INCOMPLETE — review: strict="yes" is not true or false\. Nothing ran\.$/m, bad.report)
})

test('allLenses reaches `craft review start` as --all-lenses only when true; anything but a boolean is refused', async () => {
  const on = await cliRun({ args: { allLenses: true } })
  assert.match(startOf(on.engine), /review start --cwd '[^']+' --all-lenses --record-root '\/opt\/plugin' --record '[^']+' --paged$/m)
  const off = await cliRun({ args: { allLenses: false } })
  assert.doesNotMatch(startOf(off.engine), /--all-lenses/)
  const bad = await runEngine('review', {
    args: { craftBin: '/opt/craft', allLenses: 'yes' },
    script: {},
  })
  assert.match(bad.report, /^## Verdict\n\n⚠️ INCOMPLETE — review: allLenses="yes" is not true or false\. Nothing ran\.$/m, bad.report)
})

test('unitScope reaches `craft review start` as --unit-scope only when true; anything but a boolean is refused', async () => {
  const on = await cliRun({ args: { unitScope: true } })
  assert.match(startOf(on.engine), /review start --cwd '[^']+' --unit-scope --record-root '\/opt\/plugin' --record '[^']+' --paged$/m)
  const off = await cliRun({ args: { unitScope: false } })
  assert.doesNotMatch(startOf(off.engine), /--unit-scope/)
  const bad = await runEngine('review', {
    args: { craftBin: '/opt/craft', unitScope: 'yes' },
    script: {},
  })
  assert.match(bad.report, /^## Verdict\n\n⚠️ INCOMPLETE — review: unitScope="yes" is not true or false\. Nothing ran\.$/m, bad.report)
})

test('extraLenses reaches `craft review start` as --extra-lenses: a list joined, false or [] as off, absent as nothing', async () => {
  const named = await cliRun({ args: { extraLenses: ['reviewer', "it's"] } })
  assert.match(startOf(named.engine), /review start --cwd '[^']+' --extra-lenses 'reviewer,it'\\''s' --record-root '\/opt\/plugin' --record '[^']+' --paged$/m)
  for (const off of [false, []]) {
    const run = await cliRun({ args: { extraLenses: off } })
    assert.match(startOf(run.engine), /review start --cwd '[^']+' --extra-lenses 'off' --record-root '\/opt\/plugin' --record '[^']+' --paged$/m)
  }
  const plain = await cliRun()
  assert.doesNotMatch(startOf(plain.engine), /--extra-lenses/, 'absent: the binary decides, discovering on a light pass')
  const bad = await runEngine('review', {
    args: { craftBin: '/opt/craft', extraLenses: { a: 1 } },
    script: {},
  })
  assert.match(bad.report, /^## Verdict\n\n⚠️ INCOMPLETE — review: extraLenses=\{"a":1\} is not a list of agent names\. Nothing ran\.$/m, bad.report)
})

test('gate=false starts the binary with --no-gate, so no tool builds the branch; any other value is refused', async () => {
  const off = await cliRun({ args: { gate: false } })
  assert.match(startOf(off.engine), /review start --cwd '[^']+' --no-gate --record-root '\/opt\/plugin' --record '[^']+' --paged$/m)
  const on = await cliRun({ args: { gate: true } })
  assert.doesNotMatch(startOf(on.engine), /--no-gate/)
  const bad = await runEngine('review', { args: { craftBin: '/opt/craft', gate: 'off' }, script: {} })
  assert.match(bad.report, /^## Verdict\n\n⚠️ INCOMPLETE — review: gate="off" is not true or false\. Nothing ran\.$/m, bad.report)
})

test('comment reaches `craft review start` as --comment, and the answer says what landed', async () => {
  const key = { file: 'src/lib.rs', symbol: 'fn f', ruleId: '', title: 'f returns 1 where 0 is claimed' }
  const sorting = {
    defect: 1,
    doubtful: 1,
    inDiffJudged: true,
    findings: [{ n: 1, severity: 'Medium', title: 'g', file: 'src/lib.rs', line: 9, why: 'w', fix: 'x', source: 'intent', toolRule: '', outsideDiff: false }],
  }
  const item = { record: 'D-1', kind: 'decision', severity: 'High', title: key.title, file: key.file, line: 3, doubtSigns: [], toPr: true }
  const memoryContradictions = { count: 1, doubtSignsAlone: 0, inDiffJudged: true, findings: [{ key, ...item }] }
  const prComments = {
    pr: 7,
    url: 'u',
    requested: 1,
    posted: 0,
    already: 0,
    failed: 0,
    noFile: 0,
    reason: 'gh pr view failed: HTTP 401',
    error: 'gh pr view failed: HTTP 401',
  }
  const run = await cliRun({ args: { comment: true }, over: { sorting, memoryContradictions, prComments } })
  assert.match(startOf(run.engine), /review start --cwd '[^']+' --comment --record-root '\/opt\/plugin' --record '[^']+' --paged$/m)
  assert.match(
    run.engine.report,
    /\n\n⚠️ PR comments: 0 of 1 defect\(s\) posted, 0 already on the PR — gh pr view failed: HTTP 401\.\n\nDoubtful: 1 finding\(s\) held back from the PR/,
  )
  const plain = await cliRun()
  assert.doesNotMatch(startOf(plain.engine), /--comment/)
  assert.doesNotMatch(plain.engine.report, /PR comments|Doubtful/)
  const bad = await runEngine('review', {
    args: { craftBin: '/opt/craft', comment: 'yes' },
    script: {},
  })
  assert.match(bad.report, /^## Verdict\n\n⚠️ INCOMPLETE — review: comment="yes" is not true or false\. Nothing ran\.$/m, bad.report)
})

// A submit whose output the driver could not read may still have finished the run and filed its record
// (integrations/shared/cli-review-steps.mjs, recovered): the binary's status is asked before the driver files anything.
const TASK = {
  id: 'lens-a',
  label: 'lens:a',
  model: 'opus',
  promptFile: '/tmp/run-x/tasks/a.md',
  schemaFile: '/tmp/run-x/tasks/a.schema.json',
  answerFile: '/tmp/run-x/answers/a.json',
}
/**
 * `craft review status` as the binary prints it (cli/crates/craft-review/src/status.rs, filing/said.rs): its `filing`
 * names the record, its file, the step the segment ended with — that step's own `filing` carrying what its writes lost
 * — and how many stopped parts still wait for theirs.
 * @param {{ record: string, lost?: string[], finished?: boolean }} said @param {boolean} done
 */
const statusSays = ({ record, lost = [], finished = true }, done) => {
  const recordFile = record === 'filed' ? '/store/r.json' : ''
  const ended = finished
    ? doneStep('/tmp/run-x', 'abc1234', { filing: { runDir: '', rejoin: false, lost, record, ...(recordFile ? { recordFile } : {}) } })
    : null
  const status = {
    run: '/tmp/run-x',
    phase: done ? 'done' : 'verify',
    done,
    ...(done ? { verdict: 'Block', report: '/tmp/run-x/report.md' } : {}),
    filing: { record, recordFile, finished: ended, pending: 0 },
  }
  return { exitCode: 0, stderr: '', stdout: JSON.stringify(status) }
}
/** The cause of the INCOMPLETE record the driver had the binary file. @param {{ calls: import('./engine-harness.mjs').Call[] }} run @returns {unknown} */
const filedCause = run => filedUnfinished(run)?.['cause']

/** @param {Record<string, unknown>} script */
const lostSubmit = script =>
  runEngine('review', {
    args: { craftBin: '/opt/craft', repo: '/work/repo' },
    script: {
      'step:locate': { exitCode: 0, stdout: 'root=/opt/plugin\n', stderr: '' },
      'step:start': { exitCode: 0, stderr: '', stdout: JSON.stringify({ run: '/tmp/run-x', done: false, phase: 'lenses', tasks: [TASK] }) },
      lens: 'done',
      'step:submit:1': { exitCode: 0, stderr: '', stdout: 'Error: the output was cut' },
      'step:unfinished': { exitCode: 0, stdout: '{"filed":true,"lost":[]}', stderr: '' },
      ...script,
    },
  })

test('a lost submit whose run the binary finished and filed ends as the binary left it, with no second record', async () => {
  const run = await lostSubmit({ 'step:status': statusSays({ record: 'filed' }, true) })
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:locate', 'step:start', 'lens:a', 'step:submit:1', 'step:status'],
    'no record filed by the driver',
  )
  assert.match(String(run.calls.at(-1)?.prompt), /\/opt\/craft review status --run '\/tmp\/run-x' --paged$/m)
  assert.equal(verdictLine(run.report), '⛔ Block')
  assert.doesNotMatch(run.report, /Telemetry lost|stopped at round/)
})

test("a lost submit whose finished run's record did not land has it filed again by a resume", async () => {
  const failed = { runDir: '', rejoin: false, lost: ['the run record — node is not on the PATH'], record: 'failed' }
  const run = await lostSubmit({
    'step:status': statusSays({ record: 'failed', lost: failed.lost }, true),
    'step:refile': finished('/tmp/run-x', 'abc1234'),
  })
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:locate', 'step:start', 'lens:a', 'step:submit:1', 'step:status', 'step:refile'],
  )
  assert.match(String(run.calls.at(-1)?.prompt), /review submit --run '\/tmp\/run-x' --resume --agents 1/)
  assert.equal(verdictLine(run.report), '⛔ Block')
  assert.doesNotMatch(run.report, /Telemetry lost/)
  const cut = await lostSubmit({
    'step:status': statusSays({ record: 'failed', lost: failed.lost }, true),
    'step:refile': { exitCode: 124, stdout: '', stderr: '' },
  })
  assert.ok(!cut.calls.some(c => c.label === 'step:unfinished'), 'no INCOMPLETE record of a run the binary finished')
  assert.equal(verdictLine(cut.report), '⛔ Block')
  assert.match(cut.report, /- the run record — node is not on the PATH/)
  assert.match(cut.report, /The run record can be filed again/)
})

test('a lost submit whose run the binary did not finish has its INCOMPLETE record filed by the binary, from its directory', async () => {
  // Where it stood is the binary's to say: the phase its status names, nothing when it says none (realm @nick/craft, node #479).
  for (const [status, at] of /** @type {Array<[unknown, string]>} */ ([
    [statusSays({ record: 'none', finished: false }, false), ' (the binary reports phase verify)'],
    [{ exitCode: 0, stdout: '{"run":"/tmp/run-x","done":false}', stderr: '' }, ''],
  ])) {
    const run = await lostSubmit({ 'step:status': status })
    assert.deepEqual(
      run.calls.map(c => c.label),
      ['step:locate', 'step:start', 'lens:a', 'step:submit:1', 'step:status', 'step:unfinished'],
    )
    assert.ok(run.report.includes(`review stopped${at}: the command printed no JSON`), run.report)
    assert.equal(filedCause(run), 'step', 'an unreadable step is the cause')
    assert.equal(filedUnfinished(run)?.['run'], '/tmp/run-x', 'filed from the run directory')
  }
})

test('a submit the usage limit stopped files the limit as its cause (realm @nick/craft, node #638)', async () => {
  const run = await lostSubmit({
    'step:submit:1': { limit: "You've hit your weekly limit" },
    'step:status': statusSays({ record: 'none', finished: false }, false),
  })
  assert.equal(filedCause(run), 'limit')
})

test('a lost submit whose run the binary finished without keeping its finished step says so, and files no INCOMPLETE record', async () => {
  const run = await lostSubmit({ 'step:status': statusSays({ record: 'none', finished: false }, true) })
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:locate', 'step:start', 'lens:a', 'step:submit:1', 'step:status'],
    'no record filed by the driver',
  )
  assert.doesNotMatch(run.report, /did not finish the run/)
  assert.match(
    run.report,
    /the craft binary finished the run \(Block; its report is \/tmp\/run-x\/report\.md\) but kept no finished step to file its record from/,
  )
  assert.match(run.report, /## ⚠️ Telemetry lost\n/)
})

// A status too large for the service agent to copy whole (realm @nick/craft, node #522): its findings, memory and
// sorting are unbounded, so the driver asks the binary's brief status, whose size does not grow with them.
/** `craft review status` cut off where a service agent gave up copying it. */
const cutStatus = () => {
  const whole = statusSays({ record: 'filed' }, true).stdout
  return { exitCode: 0, stderr: '', stdout: whole.slice(0, Math.floor(whole.length / 2)) }
}
/**
 * `craft review status --brief` as the binary prints it (cli/crates/craft-review/src/status.rs, brief).
 * @param {string} record @param {Record<string, unknown>} [over]
 */
const briefSays = (record, over = {}) => ({
  exitCode: 0,
  stderr: '',
  stdout: JSON.stringify({
    run: '/tmp/run-x',
    brief: true,
    phase: 'done',
    round: 2,
    done: true,
    stopped: false,
    head: 'abc1234',
    verdict: 'Block',
    line: 'Block — 1 High',
    report: '/tmp/run-x/report.md',
    filing: { record, recordFile: record === 'filed' ? '/store/r.json' : '', kept: true, pending: 0 },
    ...over,
  }),
})

test('a finished run whose step and status are too large to copy files no INCOMPLETE record, and says it read neither', async () => {
  const run = await lostSubmit({ 'step:status': cutStatus(), 'step:brief': briefSays('filed') })
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:locate', 'step:start', 'lens:a', 'step:submit:1', 'step:status', 'step:brief'],
    'one record, the binary’s: none filed by the driver',
  )
  assert.match(String(run.calls.at(-1)?.prompt), /\/opt\/craft review status --run '\/tmp\/run-x' --brief$/m)
  assert.equal(verdictLine(run.report), '⛔ Block — 1 High')
  assert.match(run.report, /The report is \/tmp\/run-x\/report\.md/)
  assert.match(run.report, /could not be read back/)
  assert.doesNotMatch(run.report, /did not finish the run|None reported/)
})

test('a paged status whose pages could not all be read falls back to the brief status, as a status too large to copy does', async () => {
  const whole = statusSays({ record: 'filed' }, true).stdout
  const page = `craft-out /tmp/run-x ${String(whole.length)} 0 10\n${whole.slice(0, 10)}\ncraft-page 10\n`
  const run = await lostSubmit({
    'step:status': { exitCode: 0, stderr: '', stdout: page },
    'step:status:page': { exitCode: 0, stderr: '', stdout: 'craft-out /tmp/run-x' },
    'step:brief': briefSays('filed'),
  })
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:locate', 'step:start', 'lens:a', 'step:submit:1', 'step:status', 'step:status:page', 'step:status:page', 'step:brief'],
    'the page asked twice, then the brief status; no INCOMPLETE record',
  )
  assert.equal(verdictLine(run.report), '⛔ Block — 1 High')
  assert.doesNotMatch(run.report, /did not finish the run/)
})

test('a finished run read only briefly, whose record did not land, has it filed again and confirmed by the brief status', async () => {
  let asked = 0
  const run = await lostSubmit({
    'step:status': cutStatus(),
    'step:brief': () => briefSays(asked++ ? 'filed' : 'failed'),
    'step:refile': { exitCode: 0, stderr: '', stdout: 'cut' },
  })
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:locate', 'step:start', 'lens:a', 'step:submit:1', 'step:status', 'step:brief', 'step:refile', 'step:brief'],
  )
  assert.equal(verdictLine(run.report), '⛔ Block — 1 High')
  assert.doesNotMatch(run.report, /Telemetry lost/)
  asked = 0
  const still = await lostSubmit({ 'step:status': cutStatus(), 'step:brief': briefSays('failed'), 'step:refile': { exitCode: 124, stdout: '', stderr: '' } })
  assert.ok(!still.calls.some(c => c.label === 'step:unfinished'), 'no INCOMPLETE record of a run the binary finished')
  assert.match(still.report, /## ⚠️ Telemetry lost\n/)
  assert.match(still.report, /The run record can be filed again/)
})

for (const brief of [false, true])
  test(`a known ${brief ? 'brief' : 'full'} ending survives refused re-filing and a refused repeated status`, async () => {
    const refused = { exitCode: 1, stdout: '', stderr: 'Permission for this action was denied. The command was not run.' }
    let asked = 0
    const run = await lostSubmit({
      'step:status': brief ? cutStatus() : statusSays({ record: 'failed', lost: ['record write failed'] }, true),
      'step:brief': () => (asked++ ? refused : briefSays('failed')),
      'step:refile': refused,
    })
    const verdict = verdictLine(run.report)
    assert.ok(verdict)
    assert.match(verdict, /^⛔ Block/)
    assert.match(run.report, /Telemetry lost/)
    assert.match(run.report, /The run record can be filed again/)
    assert.doesNotMatch(run.report, /whether the binary finished the run is unknown/)
    assert.equal(run.calls.filter(c => c.label === 'step:brief').length, brief ? 2 : 0)
    assert.ok(!run.calls.some(c => c.label === 'step:unfinished'))
  })

test('a lost submit whose status the service agent returned empty or not at all is asked in brief, and files no INCOMPLETE twin', async () => {
  for (const status of [{ exitCode: 0, stderr: '', stdout: '' }, { ok: true }]) {
    const run = await lostSubmit({ 'step:status': status, 'step:brief': briefSays('filed') })
    const labels = run.calls.map(c => c.label)
    assert.equal(labels.at(-1), 'step:brief', 'the brief status asked after the unread one')
    assert.ok(!labels.includes('step:unfinished'), 'one record, the binary’s: none filed by the driver')
    assert.equal(verdictLine(run.report), '⛔ Block — 1 High')
    assert.doesNotMatch(run.report, /did not finish the run|INCOMPLETE/)
  }
})

test('a run read only briefly keeps what says it ran weaker: degraded notes, the stop and the worktree', async () => {
  const note = 'round 1: 2 task(s) on `rust-reviewer` ran on the default agent type instead, without its rubric (no type) — the report says so'
  const run = await lostSubmit({
    'step:status': cutStatus(),
    'step:brief': briefSays('filed', {
      degraded: [note],
      stopped: true,
      stop: { cause: 'limit', text: "You've hit your session limit · resets 5pm" },
      worktree: "reviewed in craft's own worktree /w",
      prComments: { requested: 2, posted: 1, already: 0, reason: 'posted on PR #7', error: '' },
      sorting: { defect: 2, doubtful: 1 },
    }),
  })
  assert.match(run.report, /⚠️ Degraded: /)
  assert.ok(run.report.includes(`- ${note}`), run.report)
  assert.match(run.report, /stopped: usage limit reached \(You've hit your session limit · resets 5pm\)/)
  assert.match(run.report, /reviewed in craft's own worktree \/w\./)
  assert.match(run.report, /⚠️ PR comments: 1 of 2 defect\(s\) posted/)
  assert.match(run.report, /Doubtful: 1 finding\(s\) held back/)
  assert.match(run.report, /craft review submit --run '\/tmp\/run-x' --resume/)
})

test("a run read only briefly relays what its telemetry's writes lost and the stopped parts still waiting", async () => {
  const run = await lostSubmit({
    'step:status': cutStatus(),
    'step:brief': briefSays('filed', {
      filing: { record: 'filed', recordFile: '/store/r.json', kept: true, pending: 2, lost: ['the run directory — disk full'] },
    }),
  })
  assert.match(run.report, /## ⚠️ Telemetry lost\n/)
  assert.match(run.report, /the run directory — disk full/)
  assert.match(run.report, /2 stopped part\(s\) of the run/)
})

test('a run read only briefly whose re-file is read whole ends as the binary finished it, its findings listed', async () => {
  const run = await lostSubmit({ 'step:status': cutStatus(), 'step:brief': briefSays('failed'), 'step:refile': finished('/tmp/run-x', 'abc1234') })
  assert.deepEqual(
    run.calls.map(c => c.label),
    ['step:locate', 'step:start', 'lens:a', 'step:submit:1', 'step:status', 'step:brief', 'step:refile'],
  )
  assert.doesNotMatch(run.report, /not read back|Telemetry lost/)
  assert.match(run.report, /## Findings\n/)
})
