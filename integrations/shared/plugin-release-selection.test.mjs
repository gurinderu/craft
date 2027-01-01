import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { parseEnv } from 'node:util'
import { afterEach, beforeEach, test } from 'vitest'

let temp = ''
let repo = ''
beforeEach(() => {
  temp = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-release-')))
  repo = path.join(temp, 'checkout')
  fs.mkdirSync(repo)
})
afterEach(() => fs.rmSync(temp, { recursive: true, force: true }))

// Take the literal run block of just the named step. Each step gets a fresh Bash process;
// git cannot fetch or push, and neither materializer builds or publishes anything.
/** @param {string} kind @param {string} name @param {NodeJS.ProcessEnv} [extra] */
function runStep(kind, name, extra = {}) {
  const workflow = fs.readFileSync(new URL(`../../.github/workflows/${kind}-plugin.yml`, import.meta.url), 'utf8')
  const step = workflow.split(/^ {6}- /m).find(s => s.startsWith(`name: ${name}\n`))
  const body = step?.match(/^ {8}run: \|\n((?: {10}[^\n]*\n|\n)+)/m)?.[1]
  assert.ok(body, `${kind}: missing run block for ${name}`)
  const stubs = `
    git() { case "$1" in ls-remote|rev-parse) echo abc123;; config) :;; *) return 1;; esac; }
    record() { printf '%s\\0' "$@" >> "$LOG"; }
    cargo() { record cargo "$PWD" "$CARGO_TARGET_DIR" "$@"; }
    node() { case "$1 $2" in "-p "*.name*) echo craft;; "-p "*) echo 1.2.3;; *) record node "$PWD" "$@";; esac; }
  `
  return spawnSync('bash', ['-e', '-c', stubs + body.replace(/^ {10}/gm, '')], {
    cwd: repo,
    env: {
      PATH: process.env['PATH'],
      RUNNER_TEMP: temp,
      LOG: path.join(temp, 'calls'),
      GITHUB_ENV: path.join(temp, 'env'),
      REF: 'v1.2.3',
      BRANCH: `${kind}-plugin`,
      ...extra,
    },
    encoding: 'utf8',
  })
}

/** @param {string} rel */
function touch(rel) {
  const file = path.join(repo, rel)
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file, '')
}

for (const kind of ['claude-code', 'opencode']) {
  const open = kind === 'opencode'
  const tool = `materialize-${kind}`
  const shared = `integrations/shared/${tool}.mjs`
  const lib = `lib/${tool}.mjs`
  const rust = open ? 'cli/xtask/src/materialize/opencode.rs' : 'cli/xtask/src/materialize.rs'
  const step = open ? 'commit and tag the package' : 'commit the materialized delivery'
  const message = `craft v1.2.3 (abc123): ${open ? 'the OpenCode 2.x package' : 'the Claude Code plugin with its symlinks dereferenced'}`

  // Older implementations coexist with newer ones here so a change in precedence is observable.
  for (const [i, selected] of ['xtask', shared, lib].entries()) {
    test(`${kind} runs ${selected} from the release checkout`, () => {
      for (const file of ['integrations/claude-code/.claude-plugin/plugin.json', ...[rust, shared, lib].slice(i)]) touch(file)
      const guard = runStep(kind, 'require a release tag')
      assert.equal(guard.status, 0, guard.stderr + guard.stdout)
      const nextEnv = parseEnv(fs.readFileSync(path.join(temp, 'env'), 'utf8'))
      if (open) assert.equal(nextEnv['MATERIALIZER'], selected)
      const run = runStep(kind, step, nextEnv)
      assert.equal(run.status, 0, run.stderr + run.stdout)
      const call = selected === 'xtask' ? ['cargo', path.join(repo, 'cli'), path.join(temp, 'target'), 'xtask', tool] : ['node', repo, selected]
      assert.deepEqual(fs.readFileSync(path.join(temp, 'calls'), 'utf8').split('\0'), [...call, '--branch', `${kind}-plugin`, '--message', message, ''])
    })
  }
}

test('opencode refuses a release with no materializer before the commit step', () => {
  const run = runStep('opencode', 'require a release tag')
  assert.equal(run.status, 1)
  assert.match(run.stdout, /no materializer/)
  assert.ok(!fs.existsSync(path.join(temp, 'env')))
})
