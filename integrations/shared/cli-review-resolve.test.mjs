// The review engine's resolve step (integrations/shared/cli-review-steps.mjs) run in a real sh: the fetcher is the plugin's
// POSIX entry integrations/shared/craft-cli.sh, so getting the binary needs no Node, and a fetcher stamped with
// another version than the engine's is refused before it runs. The binary is put in the cache first, so no download runs.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { chmodSync, cpSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { runEngine } from './engine-harness.mjs'

const SHARED = dirname(fileURLToPath(import.meta.url))
const VERSION = /^version=(\S+) /m.exec(readFileSync(join(SHARED, 'craft-cli.sh'), 'utf8'))?.[1] ?? ''

let TMP = ''
beforeEach(() => {
  TMP = realpathSync(mkdtempSync(join(tmpdir(), 'craft-resolve-')))
})
afterEach(() => {
  rmSync(TMP, { recursive: true, force: true })
})

const RULES = 'skills/review-rules'

/**
 * A plugin root holding the shared POSIX entry and its fetch helpers, its stamp set to `version`, and one skill.
 * @param {string} version @param {string} [name]  its directory under the scratch root
 * @param {string} [skill]  the skill's, the review's rules unless given
 */
function pluginRoot(version, name = 'plugin', skill = RULES) {
  const root = join(TMP, name)
  mkdirSync(join(root, 'integrations/shared'), { recursive: true })
  for (const f of ['craft-fetch.sh', 'craft-fetch-http.sh']) cpSync(join(SHARED, f), join(root, 'integrations/shared', f))
  const cli = readFileSync(join(SHARED, 'craft-cli.sh'), 'utf8').replace(/^version=\S+ /m, `version=${version} `)
  writeFileSync(join(root, 'integrations/shared/craft-cli.sh'), cli)
  mkdirSync(join(root, skill), { recursive: true })
  writeFileSync(join(root, skill, 'SKILL.md'), '')
  return root
}

/**
 * The resolve step's script as the engine writes it, run in sh with HOME at a cache holding this version's binary and
 * the fetch's environment set to stray values the step must not pass on.
 * @param {string} craftRoot @param {Record<string, string>} [env]  more of the step's environment
 */
async function resolve(craftRoot, env = {}) {
  const repo = join(TMP, 'repo')
  mkdirSync(repo, { recursive: true })
  const home = join(TMP, 'home')
  const bin = join(home, '.craft/bin', VERSION, 'craft')
  mkdirSync(dirname(bin), { recursive: true })
  writeFileSync(bin, '#!/bin/sh\n')
  chmodSync(bin, 0o755)
  const run = await runEngine('review', { args: { repo, craftRoot }, script: { 'step:resolve': null } })
  const script = /```sh\n([\s\S]*?)```/.exec(run.calls[0]?.prompt ?? '')?.[1]
  assert.ok(script, 'the resolve step carries one sh block')
  const stray = {
    CRAFT_BIN: '/nowhere/craft',
    CRAFT_REPO: 'evil/fork',
    CRAFT_RELEASE_BASE: 'http://127.0.0.1:9/evil',
    CRAFT_API_BASE: 'http://127.0.0.1:9/api',
    CRAFT_TARGET: 'x86_64-pc-windows-msvc',
  }
  const all = { PATH: process.env['PATH'] ?? '', HOME: home, ...stray, ...env }
  return { bin, script, out: spawnSync('sh', ['-c', script], { env: all, encoding: 'utf8' }) }
}

const posix = test.skipIf(process.platform === 'win32')

posix('the resolve step gets the cached binary through craft-cli.sh, its environment pinned', async () => {
  const root = pluginRoot(VERSION)
  const { bin, script, out } = await resolve(root)
  assert.equal(out.status, 0, out.stderr)
  // CRAFT_TARGET of a Windows target, passed on, would have named craft.exe; CRAFT_BIN would have been printed.
  assert.equal(out.stdout, `root=${root}\nbin=${bin}\n`)
  assert.match(script, /CRAFT_BIN= CRAFT_REPO= CRAFT_RELEASE_BASE= CRAFT_API_BASE= CRAFT_TARGET= sh "\$CRAFT_FETCHER" --ensure --print-path/)
})

posix('a candidate stamped with another version is skipped and the next one taken', async () => {
  const other = pluginRoot('0.0.1', 'other')
  const right = pluginRoot(VERSION)
  const { bin, out } = await resolve(other, { CLAUDE_PLUGIN_ROOT: right })
  assert.equal(out.status, 0, out.stderr)
  assert.equal(out.stdout, `root=${right}\nbin=${bin}\n`)
})

posix('the installed copy taken is the one that holds the review, whichever name its plugin is under', async () => {
  const cache = 'config/plugins/cache/craft'
  const config = { CLAUDE_CONFIG_DIR: join(TMP, 'config') }
  /** @param {string} root @param {string} why @param {string} [craftRoot] */
  const takes = async (root, why, craftRoot = '') => {
    const { bin, out } = await resolve(craftRoot, config)
    assert.equal(out.stdout, `root=${root}\nbin=${bin}\n`, `${why}: ${out.stderr}`)
  }
  const old = pluginRoot(VERSION, `${cache}/craft/${VERSION}`)
  await takes(old, "today's install")
  // After the split `craft` may stay as an empty plugin.
  rmSync(old, { recursive: true })
  mkdirSync(join(old, '.claude-plugin'), { recursive: true })
  const { out } = await resolve('', config)
  assert.equal(out.status, 1)
  assert.match(out.stderr, /no file at \S+\/craft\/craft-review\/.*no file at \S+\/craft\/craft\//, 'an empty craft alone')
  const review = pluginRoot(VERSION, `${cache}/craft-review/${VERSION}`)
  await takes(review, 'beside an empty craft')
  pluginRoot(VERSION, `${cache}/craft/${VERSION}`)
  await takes(review, "the review's own name first")
  const developer = pluginRoot(VERSION, 'developer', 'skills/rust-unsafe')
  await takes(review, 'a root with no review does not end the search', developer)
  const refused = await resolve(developer)
  assert.equal(refused.out.status, 1)
  assert.match(refused.out.stderr, /craftRoot: its plugin holds no skills\/review-rules\/SKILL\.md \(/)
})

posix('with no candidate of this version the step refuses, naming each one', async () => {
  const { out } = await resolve(pluginRoot('0.0.1'))
  assert.equal(out.status, 1)
  assert.match(out.stderr, new RegExp(`craftRoot: not stamped with craft ${VERSION.replace(/\./g, '\\.')} \\(`))
  assert.match(out.stderr, /CLAUDE_PLUGIN_ROOT: unset/)
  assert.equal(out.stdout, '')
})
