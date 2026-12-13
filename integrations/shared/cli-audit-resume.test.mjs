// The audit engine's resumes and lost steps (integrations/shared/cli-step-driver.mjs over `craft audit`), scripted by
// integrations/shared/audit-engine-script.mjs: run= resumes with `submit --resume`; a run stopped on the usage limit
// says how to resume and is filed by no one here; a step that cannot be read is recovered by the binary (`craft audit
// recover`), which decides how the run ended and files what that ending files, before the driver files anything (realm
// @nick/craft, nodes #588, #731); its decisions are held by cli/bin/craft/src/recover/tests/.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { engineArgsOf, filedUnfinished, runEngine } from './engine-harness.mjs'
import {
  FILED,
  LENS_LABEL,
  RESOLVED,
  command,
  done,
  endedStatus,
  goingStatus,
  heldStatus,
  issued,
  lens,
  logged,
  pending,
  ran,
  writes,
} from './audit-engine-script.mjs'

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-audit-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

/** A run whose lens round answered and whose submit then printed `submit`, its recovery `status`. @param {unknown} submit @param {unknown} status @param {Record<string, unknown>} [more] */
const lostAfterLens = (submit, status, more = {}) =>
  runEngine('audit', {
    args: {},
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending(RUN, [lens(RUN)]),
      [LENS_LABEL]: writes({}),
      'step:submit:1': submit,
      'step:recover': status,
      'step:unfinished': FILED,
      ...more,
    },
  })

test('run= resumes the run with the binary’s submit --resume, never a start', async () => {
  const run = await runEngine('audit', { args: { run: '/r/run-1', repo: '/work/repo' }, script: { 'step:resolve': RESOLVED, 'step:resume': done('/r/run-1') } })
  assert.equal(issued(run, 'step:resume'), "/b/craft audit submit --run '/r/run-1' --resume --craft-root '/p/craft'")
  assert.deepEqual(engineArgsOf(run, 'step:resume'), { run: '/r/run-1', repo: '/work/repo' })
  assert.ok(!run.calls.some(c => c.label === 'step:start'))
  assert.match(run.report, /^## Audit\n\nVerdict: Warning/)
})

for (const [name, args, script, tail] of /** @type {[string, Record<string, unknown>, Record<string, unknown>, string][]} */ ([
  [
    'a local build with its plugin root, checked',
    { craftBin: '/b/craft', craftRoot: "/r/it's craft" },
    { 'step:root': ran("root=/r/it's craft\n") },
    " --craft-root '/r/it'\\''s craft'",
  ],
  ['a local build alone: the binary looks above itself', { craftBin: '/b/craft' }, { 'step:locate': ran('root=/l/craft\n') }, ''],
]))
  test(`a resume names the plugin root the prompts read the skills under, not the one its start froze — ${name}`, async () => {
    const run = await runEngine('audit', { args: { run: '/r/run-1', repo: '/work/repo', ...args }, script: { ...script, 'step:resume': done('/r/run-1') } })
    assert.equal(issued(run, 'step:resume'), `/b/craft audit submit --run '/r/run-1' --resume${tail}`)
  })

test('a run the binary stopped on the usage limit says how to resume it and is filed by no driver here', async () => {
  const stopped = ran({
    run: RUN,
    done: true,
    phase: 'verify',
    stopped: { cause: 'limit', text: 'weekly limit' },
    line: 'stopped: usage limit reached (weekly limit)',
    resume: 'r',
  })
  const run = await runEngine('audit', { args: {}, script: { 'step:resolve': RESOLVED, 'step:start': stopped } })
  assert.match(run.report, /^## Audit\n\n⚠️ INCOMPLETE — stopped: usage limit reached \(weekly limit\)\. The run is in /)
  assert.ok(run.report.includes(`craft:audit run=${RUN}`), run.report)
  assert.deepEqual(logged(run), [])
})

for (const missing of ['report', 'verdict'])
  test(`a finished step that names no ${missing} is recovered by the binary`, async () => {
    const run = await lostAfterLens(done(RUN, { [missing]: undefined }), endedStatus(RUN))
    assert.match(command(run, 'step:recover'), /^\/b\/craft audit recover --run '[^']+' --output-tokens \d+ --craft-root '\/p\/craft'$/)
    assert.match(run.report, /^## Audit\n\nVerdict: Warning/)
    assert.deepEqual(logged(run), [])
  })

test('a lost submit of a pass that left a finding unjudged reads INCOMPLETE from the recovery', async () => {
  const run = await lostAfterLens(null, endedStatus(RUN, { verdict: 'INCOMPLETE', unjudged: 2, resume: 'r' }))
  assert.ok(run.report.startsWith('## Audit\n\n⚠️ INCOMPLETE — verdict INCOMPLETE: '), run.report)
  assert.ok(run.report.includes('unjudged=2 finding(s)'), run.report)
  assert.deepEqual(logged(run), [])
})

test('a lost submit of a run still going stops it INCOMPLETE where the binary says, filed by the binary from its directory', async () => {
  const run = await lostAfterLens(null, goingStatus(RUN))
  assert.match(run.report, /^## Audit\n\n⚠️ INCOMPLETE — audit stopped \(the binary reports the lens phase\): /)
  assert.deepEqual(logged(run), [], 'the binary filed it')
  // The tokens spent up to the recovery: its own service step is not yet counted.
  assert.equal(command(run, 'step:recover'), `/b/craft audit recover --run '${RUN}' --output-tokens 5000 --craft-root '/p/craft'`)
})

test('a lost submit whose recovery could not be read stops the run and has the binary file the lost step', async () => {
  const run = await lostAfterLens(null, ran('cut'))
  const filed = filedUnfinished(run)
  assert.deepEqual([filed?.kind, filed?.['run'], filed?.['lost']], ['audit', RUN, 'step'])
  assert.equal(command(run, 'step:unfinished'), `/b/craft audit unfinished --run '${RUN}' --lost 'step' --output-tokens 6000`)
})

for (const [name, stopFiling, says, lost] of /** @type {[string, Record<string, unknown>, string, string][]} */ ([
  ['in the run store', { filed: true, lost: [] }, "The stop's INCOMPLETE record is in the run store.", ''],
  [
    'lost',
    { filed: false, lost: ['the run record — read-only store'] },
    "The stop's INCOMPLETE record did not land; what was lost is said below.",
    '- the run record — read-only store',
  ],
  [
    'waiting in a conflicting filing intent',
    { filed: false, lost: [], why: 'it waits at /s/x.json — run `jq . /s/x.json`', pending: '/s/x.json' },
    "The stop's INCOMPLETE record waits in a conflicting filing intent; the line below says where it waits and how to let it land.",
    '- the run record (it waits in a conflicting filing intent) — it waits at /s/x.json — run `jq . /s/x.json`',
  ],
  ['filed already', { filed: false, lost: [], why: 'the run files no record' }, 'No INCOMPLETE record of the stop was filed now: the run files no record.', ''],
]))
  test(`a stop on the limit the binary filed says what that filing did — ${name} (realm @nick/craft, node #946)`, async () => {
    const stopped = ran({
      run: RUN,
      done: true,
      phase: 'verify',
      stopped: { cause: 'limit', text: 'weekly limit' },
      line: 'stopped: usage limit reached (weekly limit)',
      resume: 'r',
      stopFiling,
    })
    const run = await runEngine('audit', { args: {}, script: { 'step:resolve': RESOLVED, 'step:start': stopped } })
    assert.ok(run.report.includes(`alone.\n\n${says}`), run.report)
    assert.ok(!run.report.includes('No run record is filed until'), run.report)
    if (lost) assert.ok(run.report.includes(lost), run.report)
    assert.deepEqual(logged(run), [])
  })

test('a lost submit of a run the binary stopped on the limit ends stopped, filed by no one here', async () => {
  const run = await lostAfterLens(null, heldStatus(RUN, 'weekly limit'))
  assert.match(run.report, /^## Audit\n\n⚠️ INCOMPLETE — stopped: usage limit reached \(weekly limit\)\. The run is in /)
  assert.deepEqual(logged(run), [])
})

for (const [name, stopFiling, says, lost] of /** @type {[string, Record<string, unknown>, string, string][]} */ ([
  ['in the run store', { filed: true, lost: [] }, "The stop's INCOMPLETE record is in the run store.", ''],
  [
    'lost',
    { filed: false, lost: ['the run record — read-only store'] },
    "The stop's INCOMPLETE record did not land; what was lost is said below.",
    '- the run record — read-only store',
  ],
]))
  test(`a lost submit's recovery that filed the held stop says what that filing did — ${name} (realm @nick/craft, node #946)`, async () => {
    const held = { run: RUN, phase: 'lens', pass: 1, done: false, tasks: [], stopped: { cause: 'limit', text: 'weekly limit' }, stopFiling }
    const run = await lostAfterLens(null, ran({ run: RUN, ending: 'finished', step: held }))
    assert.match(run.report, /^## Audit\n\n⚠️ INCOMPLETE — stopped: usage limit reached \(weekly limit\)\. The run is in /)
    assert.ok(run.report.includes(says), run.report)
    if (lost) assert.ok(run.report.includes(lost), run.report)
    else assert.ok(!run.report.includes('did not land'), run.report)
    assert.deepEqual(logged(run), [], 'the recovery filed it, no driver here')
  })

test('a resumed run with no repository named that stops is filed from its directory, which names its repository', async () => {
  const run = await runEngine('audit', { args: { run: '/r/run-1' }, script: { 'step:resolve': RESOLVED, 'step:resume': null, 'step:unfinished': FILED } })
  assert.match(run.report, /^## Audit\n\n⚠️ INCOMPLETE — audit stopped: .+\. The run is in \/r\/run-1\./)
  assert.equal(filedUnfinished(run)?.['run'], '/r/run-1')
  assert.equal(logged(run).length, 1)
})

test('run= on an audit its start cut short during the gate says to start a new one, and offers no resume', async () => {
  const run = await runEngine('audit', {
    args: { run: RUN },
    script: { 'step:resolve': RESOLVED, 'step:resume': null, 'step:recover': goingStatus(RUN, { gateCut: true }), 'step:unfinished': FILED },
  })
  assert.ok(run.report.includes('its start was cut short while the mechanical gate ran, so no lens ran'), run.report)
  assert.ok(run.report.includes('Start a new audit: launch `craft:audit` again without run=.'), run.report)
  assert.doesNotMatch(run.report, /craft:audit run=/, run.report)
})
