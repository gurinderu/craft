// The audit engine's resumes and lost steps (integrations/shared/cli-step-driver.mjs over `craft audit`), scripted by
// integrations/shared/audit-engine-script.mjs: run= resumes with `submit --resume`; a run stopped on the usage limit
// says how to resume and is filed by no one here; a step that cannot be read is read back from the binary's status, in
// the shape `craft audit status` prints, before anything is filed (realm @nick/craft, node #588).
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { engineArgsOf, filedUnfinished, runEngine } from './engine-harness.mjs'
import { command, done, endedStatus, FILED, goingStatus, issued, lens, LENS_LABEL, logged, pending, ran, RESOLVED, writes } from './audit-engine-script.mjs'

let RUN = ''
beforeEach(() => {
  RUN = mkdtempSync(join(tmpdir(), 'craft-audit-'))
})
afterEach(() => {
  rmSync(RUN, { recursive: true, force: true })
})

/** A run whose lens round answered and whose submit then printed `submit`, its status `status`. @param {unknown} submit @param {unknown} status @param {Record<string, unknown>} [more] */
const lostAfterLens = (submit, status, more = {}) =>
  runEngine('audit', {
    args: {},
    script: {
      'step:resolve': RESOLVED,
      'step:start': pending(RUN, [lens(RUN)]),
      [LENS_LABEL]: writes({}),
      'step:submit:1': submit,
      'step:status': status,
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

test('a run the binary stopped on the usage limit says how to resume it and is filed by no one here', async () => {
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
  test(`a finished step that names no ${missing} is read back from the status`, async () => {
    const run = await lostAfterLens(done(RUN, { [missing]: undefined }), endedStatus(RUN))
    assert.match(command(run, 'step:status'), /^\/b\/craft audit status --run /)
    assert.match(run.report, /^## Audit\n\nVerdict: Warning/)
    assert.deepEqual(logged(run), [])
  })

test('a lost submit of a pass that left a finding unjudged reads INCOMPLETE from the status', async () => {
  const run = await lostAfterLens(null, endedStatus(RUN, { verdict: 'INCOMPLETE', unjudged: 2, resume: 'r' }))
  assert.ok(run.report.startsWith('## Audit\n\n⚠️ INCOMPLETE — verdict INCOMPLETE: '), run.report)
  assert.ok(run.report.includes('unjudged=2 finding(s)'), run.report)
  assert.deepEqual(logged(run), [])
})

test('a lost submit of a run still going stops it INCOMPLETE, filed by the binary from its directory with the stop’s cause', async () => {
  const run = await lostAfterLens(null, goingStatus(RUN))
  assert.match(run.report, /^## Audit\n\n⚠️ INCOMPLETE — audit stopped \(the binary reports the lens phase\): /)
  const filed = filedUnfinished(run)
  assert.deepEqual([filed?.kind, filed?.['run'], filed?.['cause']], ['audit', RUN, 'step'])
  assert.equal(command(run, 'step:unfinished'), `/b/craft audit unfinished --run '${RUN}' --cause 'step' --output-tokens 6000`)
})

test('a lost submit of a finished pass whose record did not land has it filed again', async () => {
  const run = await lostAfterLens(null, endedStatus(RUN, { filing: { pass: 1, record: 'failed', file: '', lost: ['x'] } }), { 'step:refile': done(RUN) })
  assert.equal(command(run, 'step:refile'), `/b/craft audit submit --run '${RUN}' --resume --craft-root '/p/craft'`)
  assert.doesNotMatch(run.report, /Telemetry lost/)
})

test('a lost submit of a run the binary stopped on the limit ends stopped, filed by no one here', async () => {
  const run = await lostAfterLens(null, goingStatus(RUN, { stopped: { cause: 'limit', text: 'weekly limit' } }))
  assert.match(run.report, /^## Audit\n\n⚠️ INCOMPLETE — stopped: usage limit reached \(weekly limit\)\. The run is in /)
  assert.deepEqual(logged(run), [])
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
    script: { 'step:resolve': RESOLVED, 'step:resume': null, 'step:status': goingStatus(RUN, { gateCut: true, tasks: [] }), 'step:unfinished': FILED },
  })
  assert.ok(run.report.includes('its start was cut short while the mechanical gate ran, so no lens ran'), run.report)
  assert.ok(run.report.includes('Start a new audit: launch `craft:audit` again without run=.'), run.report)
  assert.doesNotMatch(run.report, /craft:audit run=/, run.report)
})
