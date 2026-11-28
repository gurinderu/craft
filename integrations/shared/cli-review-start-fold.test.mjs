// A start whose first page named its run, recovered through status and not finished, files a fallback INCOMPLETE
// record; the run's later resume files its own. Both are written into one real store — the driver's through the real
// logger, the binary's through the replay of its own filing — and must share the key the store folds a run's parts by
// (cli/crates/craft-store/src/parts.rs, part_key: kind, name, project, cliRun, of a CLI record) (realm @nick/craft,
// node #761).
import { afterAll, test } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { runEngine } from './engine-harness.mjs'
import { asBinaryFiling, asLogger } from './logger-replay.mjs'

/** @type {string[]} */
const made = []
afterAll(() => {
  for (const dir of made) fs.rmSync(dir, { recursive: true, force: true })
})
/** @param {string} prefix */
const tmp = prefix => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), prefix)))
  made.push(dir)
  return dir
}
/** @param {string[]} args @param {string} cwd */
const git = (args, cwd) =>
  spawnSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', '-c', 'commit.gpgsign=false', ...args], { cwd, encoding: 'utf8' }).stdout.trim()

const VERSION = JSON.parse(fs.readFileSync(new URL('../claude-code/.claude-plugin/plugin.json', import.meta.url), 'utf8')).version
const REFUSED = 'Permission for this action was denied. The command was not run.'

/** The store's records, each file but the index. @param {string} store @returns {Array<Record<string, unknown>>} */
const records = store =>
  fs
    .readdirSync(store)
    .filter(f => f.endsWith('.json'))
    .map(f => JSON.parse(fs.readFileSync(path.join(store, f), 'utf8')))

/** The key the store folds a CLI record's parts by, as part_key builds it; null for a record it does not fold. */
const partKey = (/** @type {Record<string, unknown>} */ r) =>
  r['driver'] === 'cli' && typeof r['cliRun'] === 'string' && r['cliRun'] ? JSON.stringify([r['kind'], r['name'], r['project'], r['cliRun']]) : null

test("a recovered start's fallback record and its resume's record share the store's fold key", async () => {
  const repo = tmp('craft-fold-repo-')
  const store = tmp('craft-fold-store-')
  const run = tmp('craft-fold-run-')
  git(['init', '-q', '-b', 'feat/x'], repo)
  fs.writeFileSync(path.join(repo, 'lib.rs'), 'pub fn f() {}\n')
  git(['add', 'lib.rs'], repo)
  git(['commit', '-q', '-m', 'a'], repo)
  const head = git(['rev-parse', 'HEAD'], repo)

  const step = JSON.stringify({ run, done: false, tasks: [] })
  const status = { run, phase: 'verify', done: false, filing: { record: 'none', recordFile: '', finished: null, pending: 0 } }
  const lost = await runEngine('review', {
    args: { repo, craftBin: '/opt/craft' },
    script: {
      'step:locate': { exitCode: 0, stdout: 'root=/opt/plugin\n', stderr: '' },
      'step:start': { exitCode: 0, stderr: '', stdout: `craft-out ${run} ${String(step.length)} 0 5\n${step.slice(0, 5)}\ncraft-page 5\n` },
      'step:start:page': { exitCode: 1, stdout: '', stderr: REFUSED },
      'step:status': { exitCode: 0, stderr: '', stdout: JSON.stringify(status) },
      'log-run': (/** @type {{ prompt: string }} */ { prompt }) => asLogger(prompt, repo, store),
    },
  })
  assert.ok(lost.report.includes(`craft:review run=${run}`), lost.report)

  const resumed = { run, done: true, report: `${run}/report.md`, verdict: 'Block', line: 'Block', head, base: 'origin/main', findings: [], notRun: [] }
  await asBinaryFiling([[{ ...resumed, filing: { runDir: '', rejoin: false, lost: [], record: 'filed' } }, 0]], { repo, store, craftVersion: VERSION })

  const filed = records(store)
  const fallback = filed.find(r => String(r['verdict']).startsWith('INCOMPLETE'))
  const finished = filed.find(r => r['verdict'] === 'Block')
  assert.ok(fallback && finished, JSON.stringify(filed.map(r => r['verdict'])))
  assert.equal(fallback['cliRun'], run)
  assert.notEqual(partKey(fallback), null, 'the fallback record is a part the store folds')
  assert.equal(partKey(fallback), partKey(finished), 'one run: the store folds the stopped part into the finished record')
})
