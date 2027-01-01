// The plugin left behind under the name `craft` on Claude Code (realm @nick/craft, #1112): its manifest, and its
// SessionStart hook run as the harness runs it: the command of hooks.json through `sh -c`, the plugin in a cache laid
// out as Claude Code lays it, over a scratch home and a scratch project with a worktree.
import { beforeEach, onTestFinished, test } from 'vitest'
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { ROOT } from './repo-root.mjs'
import { writeExecutable } from './write-executable.mjs'

const MOVED = path.join(ROOT, 'integrations', 'moved', 'claude-code')
/** @param {...string} file */
const json = (...file) => JSON.parse(fs.readFileSync(path.join(...file), 'utf8'))
const LINE = json(MOVED, 'hooks', 'moved.json')
/** @type {{ matcher: string, hooks: { type: string, command: string }[] }[]} */
const STARTS = json(MOVED, 'hooks', 'hooks.json').hooks.SessionStart
const COMMAND = STARTS[0]?.hooks[0]?.command ?? ''

test('the manifest is `craft` at the version of the whole delivery, the two plugins its optional dependencies', () => {
  const manifest = json(MOVED, '.claude-plugin', 'plugin.json')
  assert.equal(manifest.name, 'craft')
  assert.equal(manifest.version, json(ROOT, 'integrations', 'claude-code', '.claude-plugin', 'plugin.json').version)
  assert.deepEqual(manifest.optionalDependencies, ['craft-review', 'craft-developer'])
  assert.equal('dependencies' in manifest, false, 'with a hard dependency missing Claude Code loads neither the plugin nor its hook')
  const moved = json(ROOT, 'release-please-config.json').packages['.']['extra-files'].filter((/** @type {{ path: string }} */ f) =>
    f.path.startsWith('integrations/moved/claude-code/'),
  )
  assert.deepEqual(moved, [{ type: 'json', path: 'integrations/moved/claude-code/.claude-plugin/plugin.json', jsonpath: '$.version' }])
})

test('every JSON manifest release-please rewrites is left out of the format check, which its own serializer would turn red', () => {
  const ignored = fs.readFileSync(path.join(ROOT, '.prettierignore'), 'utf8').split('\n')
  /** @type {{ type: string, path: string }[]} */
  const moved = json(ROOT, 'release-please-config.json').packages['.']['extra-files']
  assert.deepEqual(
    moved.filter(f => f.type === 'json' && !ignored.includes(f.path)),
    [],
  )
})

test('the one hook runs at a session start and names a script that is there', () => {
  assert.deepEqual(
    STARTS.map(s => [s.matcher, s.hooks.length]),
    [['startup|resume|clear', 1]],
  )
  const script = /"\$\{CLAUDE_PLUGIN_ROOT\}\/([^"]+)"/.exec(COMMAND)?.[1] ?? 'no script'
  assert.ok(fs.statSync(path.join(MOVED, script)).isFile())
})

test('the line gives the person both install commands and the model the one of the review', () => {
  const { hookEventName, additionalContext } = LINE.hookSpecificOutput
  assert.equal(hookEventName, 'SessionStart')
  for (const plugin of ['craft-review', 'craft-developer']) assert.ok(LINE.systemMessage.includes(`\`claude plugin install ${plugin}@craft\``), plugin)
  assert.ok(additionalContext.includes('`claude plugin install craft-review@craft`'))
})

let T = ''
beforeEach(() => {
  T = fs.mkdtempSync(path.join(os.tmpdir(), 'craft moved '))
  onTestFinished(() => {
    fs.rmSync(T, { recursive: true, force: true })
  })
  fs.cpSync(MOVED, path.join(T, 'cache/craft/craft/0.0.0'), { recursive: true })
  for (const dir of ['home', 'config', 'bin', 'other', 'project/sub']) fs.mkdirSync(path.join(T, dir), { recursive: true })
  const git = (/** @type {string[]} */ ...args) =>
    execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@example.invalid', ...args], {
      cwd: path.join(T, 'project'),
      env: { PATH: process.env['PATH'], HOME: T },
    })
  git('init', '-q')
  git('commit', '-q', '--allow-empty', '-m', 'x')
  git('worktree', 'add', '-q', path.join(T, 'worktree'))
})

/** @param {string} dir @param {string} text */
function settings(dir, text, file = 'settings.json') {
  fs.mkdirSync(path.join(T, dir), { recursive: true })
  fs.writeFileSync(path.join(T, dir, file), text)
}
const named = (/** @type {boolean} */ on, indent = 2) => JSON.stringify({ enabledPlugins: { 'craft@craft': true, 'craft-review@craft': on } }, null, indent)
const cached = () => fs.mkdirSync(path.join(T, 'cache/craft/craft-review/0.0.0'), { recursive: true })

/** What the hook says in a session of `dir`, held to exit 0 and to the whole line or nothing. @param {string} [dir] @param {Record<string, string | undefined>} [env] */
function says(dir = 'project', env = {}) {
  const r = spawnSync('sh', ['-c', COMMAND], {
    cwd: path.join(T, dir),
    encoding: 'utf8',
    env: {
      PATH: `${path.join(T, 'bin')}:${process.env['PATH'] ?? ''}`,
      HOME: path.join(T, 'home'),
      CLAUDE_PLUGIN_ROOT: path.join(T, 'cache/craft/craft/0.0.0'),
      CLAUDE_PROJECT_DIR: path.join(T, dir),
      ...env,
    },
  })
  assert.equal(r.status, 0, r.stderr)
  if (r.stdout) assert.deepEqual(JSON.parse(r.stdout), LINE)
  return r.stdout !== ''
}

test('craft-review on by the user settings: silent, in CLAUDE_CONFIG_DIR too, which then stands for the home', () => {
  cached()
  settings('home/.claude', named(true))
  assert.equal(says(), false)
  const env = { CLAUDE_CONFIG_DIR: path.join(T, 'config') }
  assert.equal(says('project', env), true)
  settings('config', named(true))
  assert.equal(says('project', env), false)
})

test('on by the committed project settings: silent in that project alone, for a subdirectory and a worktree take no settings.json of the checkout', () => {
  cached()
  settings('project/.claude', named(true))
  assert.deepEqual(
    ['project', 'project/sub', 'worktree', 'other'].map(dir => says(dir)),
    [false, true, true, true],
  )
  assert.equal(says('project', { CLAUDE_PROJECT_DIR: undefined }), false, 'the project is the working directory')
})

test('on by the local project settings: silent there, in a subdirectory and in a worktree, with or without a home', () => {
  cached()
  settings('project/.claude', named(true), 'settings.local.json')
  assert.deepEqual(
    ['project', 'project/sub', 'worktree', 'other'].map(dir => says(dir)),
    [false, false, false, true],
  )
  assert.equal(says('project', { HOME: undefined }), false)
  settings('other/.claude', named(true), 'settings.local.json')
  assert.equal(says('other'), false, 'outside a repository')
})

test("on by a worktree's own local settings: silent in that worktree alone", () => {
  cached()
  settings('worktree/.claude', named(true, 0), 'settings.local.json')
  assert.deepEqual(
    ['worktree', 'project'].map(dir => says(dir)),
    [false, true],
  )
})

test('turned off by its user: silent, whether or not it is still in the cache', () => {
  settings('home/.claude', named(false))
  assert.equal(says(), false)
  cached()
  assert.equal(says(), false)
  settings('home/.claude', named(true))
  settings('project/.claude', named(false), 'settings.local.json')
  fs.rmSync(path.join(T, 'cache/craft/craft-review'), { recursive: true })
  assert.equal(says(), false, 'off in this project alone')
})

test('never installed, or uninstalled and still in the cache: the line', () => {
  assert.equal(says(), true)
  cached()
  assert.equal(says(), true)
  settings('home/.claude', '{ "enabledPlugins": {} }')
  assert.equal(says(), true)
})

test('on by the settings and absent from the cache: the line', () => {
  settings('home/.claude', named(true))
  assert.equal(says(), true)
  fs.mkdirSync(path.join(T, 'cache/craft/craft-review'))
  assert.equal(says(), true, 'a directory with no version in it')
})

test('loaded from outside the cache: the settings alone decide, in a checkout at craft/craft too, where CI keeps this one', () => {
  for (const dir of ['plugin', 'work/craft/craft/integrations/moved/claude-code']) {
    const env = { CLAUDE_PLUGIN_ROOT: path.join(T, dir) }
    fs.cpSync(MOVED, env.CLAUDE_PLUGIN_ROOT, { recursive: true })
    settings('home/.claude', '{}')
    assert.equal(says('project', env), true, dir)
    settings('home/.claude', named(true))
    assert.equal(says('project', env), false, dir)
  }
})

test('settings that cannot be read, are broken or name something else: the line', () => {
  cached()
  fs.mkdirSync(path.join(T, 'home/.claude/settings.json'), { recursive: true })
  assert.equal(says(), true, 'not a file')
  for (const text of ['{ broken', '{"enabledPlugins":{"my-craft-review@craft":true,"craft-review@crafts":true}}', '{"x":["craft-review@craft"],"y":true}']) {
    settings('other/.claude', text)
    assert.equal(says('other'), true, text)
  }
  assert.equal(says('project', { HOME: undefined, CLAUDE_PROJECT_DIR: undefined }), true, 'nothing set')
})

test('git missing, or one that prints back the option it does not know: the other settings still decide', () => {
  cached()
  for (const git of ['exit 127', 'echo --path-format=absolute\necho .git']) {
    writeExecutable(path.join(T, 'bin/git'), `#!/bin/sh\n${git}\n`)
    fs.rmSync(path.join(T, 'home/.claude'), { recursive: true, force: true })
    assert.equal(says(), true, git)
    settings('home/.claude', named(true))
    assert.equal(says(), false, git)
  }
})

test('a hook that cannot run fails no session', () => {
  fs.rmSync(path.join(T, 'cache/craft/craft/0.0.0/hooks'), { recursive: true })
  assert.equal(says(), false)
})
