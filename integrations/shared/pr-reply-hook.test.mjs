// The PreToolUse Bash hook in hooks/hooks.json, integrations/shared/pr-reply-hook.sh, which runs `craft hook pr-reply`
// (realm @nick/craft, node #838), run as the harness runs it: the command line through `sh -c`, CLAUDE_PLUGIN_ROOT the
// Claude Code delivery, HOME a fresh one, the hook input on stdin. The binary's own decision is the CLI's tests'
// (cli/bin/craft/tests/pr_reply_hook.rs); this holds what the script around it does: its text test, the fail-open
// line, and the repo test that keeps that line where the hooks speak.
import { beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { execFileSync, spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { performance } from 'node:perf_hooks'

const ROOT = path.resolve(import.meta.dirname, '../..')
const SCRIPT = path.join(ROOT, 'integrations/shared', 'pr-reply-hook.sh')
const VERSION = JSON.parse(fs.readFileSync(path.join(ROOT, '.release-please-manifest.json'), 'utf8'))['.']
const HOOKS = JSON.parse(fs.readFileSync(path.join(ROOT, 'integrations', 'claude-code', 'hooks', 'hooks.json'), 'utf8'))

/** The one PreToolUse Bash hook that runs the script, and no other hook runs it. @returns {{ command: string, timeout: number }} */
function prReply() {
  /** @type {Record<string, { matcher?: string, hooks: { command: string, timeout: number }[] }[]>} */
  const all = HOOKS.hooks
  const runs = Object.entries(all).flatMap(([event, groups]) =>
    groups.flatMap(g => g.hooks.filter(h => h.command.includes('integrations/shared/pr-reply-hook.sh')).map(h => ({ event, matcher: g.matcher, h }))),
  )
  assert.deepEqual(
    runs.map(r => [r.event, r.matcher]),
    [['PreToolUse', 'Bash']],
  )
  return /** @type {{ command: string, timeout: number }} */ (runs.map(r => r.h)[0])
}

let HOME = ''
let REPO = ''
beforeEach(() => {
  HOME = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-prreply-home-'))
  REPO = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-prreply-repo-')))
  fs.mkdirSync(path.join(REPO, '.git'))
  fs.writeFileSync(path.join(REPO, 'AGENTS.md'), 'Every pull request gets a review.\n')
})

/** The hook run on `command`; its exit code and stdout. @param {string} command @param {Record<string, string>} [extra] @param {string} [cwd] @param {string} [session] */
function run(command, extra = {}, cwd = REPO, session = 's') {
  const input = JSON.stringify({ session_id: session, cwd, hook_event_name: 'PreToolUse', tool_name: 'Bash', tool_input: { command } })
  const env = { PATH: process.env['PATH'] ?? '', HOME, CLAUDE_PLUGIN_ROOT: path.join(ROOT, 'integrations', 'claude-code'), ...extra }
  try {
    return { code: 0, stdout: execFileSync('sh', ['-c', prReply().command], { input, env, encoding: 'utf8' }) }
  } catch (e) {
    const err = /** @type {{ status: number, stdout: string }} */ (e)
    return { code: err.status, stdout: err.stdout }
  }
}

/** The binary of this version in the cache, a script with `body`. @param {string} body */
function cache(body) {
  const dir = path.join(HOME, '.craft', 'bin', VERSION)
  fs.mkdirSync(dir, { recursive: true })
  fs.writeFileSync(path.join(dir, 'craft'), `#!/bin/sh\n${body}\n`, { mode: 0o755 })
}

/** @param {string} stdout */
const human = stdout => /** @type {{ systemMessage: string }} */ (JSON.parse(stdout)).systemMessage
const ABSENT = `craft: could not check this PR reply for a re-review of its fix commits: the craft binary ${VERSION} is not on this machine yet (`

test('a command that names no publication to a pull request runs nothing and says nothing', () => {
  cache('touch "$HOME/ran"; echo ran')
  for (const command of ['git push', 'gh pr view 7', 'gh pr create --fill', 'cargo test', 'ls']) {
    assert.deepEqual(run(command, {}, '/x'), { code: 0, stdout: '' }, command)
  }
  // A fixed directory, so no random letters spell `gh` in the input.
  assert.deepEqual(run('echo pr comment', {}, '/x'), { code: 0, stdout: '' })
  assert.ok(!fs.existsSync(path.join(HOME, 'ran')))
})

test("the cached binary gets each publishing command's input, and its refusal is the hook's output", () => {
  const deny = '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"r"}}'
  cache(`cat >> "$HOME/input"; echo >> "$HOME/input"; printf '%s' "$*" > "$HOME/args"; printf '%s\\n' '${deny}'`)
  const commands = [
    'gh pr comment 7 -b ok',
    'rtk gh pr review 7 --approve',
    'gh api repos/o/r/pulls/7/comments/5/replies -f body=x',
    'gh api -X POST repos/o/r/issues/7/comments -F body=@b',
    'gh api repos/o/r/pulls/7/reviews --input r.json',
    'gh pr \\\n  comment 7 -b ok',
    'gh pr  review 7 --approve',
    'gh \\\n  pr comment 7 -b ok',
    'gh\tpr review 7 --approve',
    'cd x && /usr/bin/gh  api repos/o/r/pulls/7/reviews -f event=COMMENT',
    '"gh" pr comment 7 -b ok',
    "gh 'pr' comment 7 -b ok",
    'gh "pr" review 7 --approve',
    "gh 'api' repos/o/r/issues/7/comments -f body=x",
  ]
  for (const command of commands) assert.deepEqual(run(command), { code: 0, stdout: `${deny}\n` }, command)
  assert.equal(fs.readFileSync(path.join(HOME, 'args'), 'utf8'), 'hook pr-reply')
  const seen = fs
    .readFileSync(path.join(HOME, 'input'), 'utf8')
    .trim()
    .split('\n')
    .map(l => JSON.parse(l).tool_input.command)
  assert.deepEqual(seen, commands)
})

test('with no binary cached it fails open: one line where the hooks speak, silence elsewhere, no download', () => {
  const said = run('gh pr comment 7 -b ok')
  assert.equal(said.code, 0)
  assert.ok(human(said.stdout).startsWith(ABSENT), said.stdout)
  fs.writeFileSync(path.join(REPO, 'AGENTS.md'), 'Build with cargo.\n')
  assert.deepEqual(run('gh pr comment 7 -b ok', {}, REPO, 't'), { code: 0, stdout: '' })
  fs.writeFileSync(path.join(REPO, 'AGENTS.md'), 'Every pull request gets a review.\n')
  assert.deepEqual(run('gh pr comment 7 -b ok', { CRAFT_ROLE_HOOK: '0' }, REPO, 'u'), { code: 0, stdout: '' })
  assert.ok(!fs.existsSync(path.join(HOME, '.craft', 'bin')), 'no download')
})

test('an absent or failing binary is said once per session and repo; without HOME it is silent', () => {
  const said = (/** @type {string} */ session, cwd = REPO) => run('gh pr comment 7 -b ok', {}, cwd, session).stdout
  const absent = ['a', 'a', 'b', 'b'].map(session => said(session))
  assert.deepEqual(
    absent.map(out => out !== ''),
    [true, false, true, false],
  )
  assert.ok(human(absent[0] ?? '').startsWith(ABSENT))
  const other = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-prreply-repo-')))
  fs.mkdirSync(path.join(other, '.git'))
  fs.writeFileSync(path.join(other, 'AGENTS.md'), 'Every pull request gets a review.\n')
  assert.ok(human(said('a', other)).startsWith(ABSENT), 'another repo, the same session')
  cache('exit 3')
  assert.deepEqual(
    ['f', 'f', 'g'].map(session => said(session) !== ''),
    [true, false, true],
  )
  fs.rmSync(path.join(HOME, '.craft', 'bin'), { recursive: true })
  const env = { PATH: process.env['PATH'] ?? '', CLAUDE_PLUGIN_ROOT: path.join(ROOT, 'integrations', 'claude-code') }
  const input = JSON.stringify({ session_id: 'h', cwd: REPO, tool_name: 'Bash', tool_input: { command: 'gh pr comment 7' } })
  for (const bin of [{}, { CRAFT_BIN: path.join(REPO, 'absent-craft') }]) {
    const out = spawnSync('sh', ['-c', prReply().command], { input, env: { ...env, ...bin }, encoding: 'utf8' })
    assert.deepEqual([out.status, out.stdout, out.stderr], [0, '', ''], JSON.stringify(bin))
  }
})

test('its marker makes ~/.craft private to its user, whatever the umask (realm #653)', () => {
  const input = JSON.stringify({
    session_id: 's',
    cwd: REPO,
    hook_event_name: 'PreToolUse',
    tool_name: 'Bash',
    tool_input: { command: 'gh pr comment 7 -b ok' },
  })
  const env = { PATH: process.env['PATH'] ?? '', HOME, CLAUDE_PLUGIN_ROOT: path.join(ROOT, 'integrations', 'claude-code') }
  const out = spawnSync('sh', ['-c', `umask 002; ${prReply().command}`], { input, env, encoding: 'utf8' })
  assert.ok(human(out.stdout).startsWith(ABSENT), out.stdout)
  assert.equal(fs.readdirSync(path.join(HOME, '.craft', 'hook-failed')).length, 1)
  assert.equal(fs.statSync(path.join(HOME, '.craft')).mode & 0o777, 0o700)
})

test('a 400 KB command is let go in well under a second, under dash and bash', () => {
  const shells = ['dash', 'bash'].filter(sh => spawnSync(sh, ['-c', ':']).status === 0)
  assert.ok(shells.includes('bash'), 'bash is on PATH')
  const env = { PATH: process.env['PATH'] ?? '', HOME, CLAUDE_PLUGIN_ROOT: path.join(ROOT, 'integrations', 'claude-code') }
  const words = ['high right though github.com/o/r ', 'right high review though gh-x\n']
  for (const sh of shells) {
    for (const word of words) {
      const command = `cat > f <<EOF\n${word.repeat(13_000)}EOF`
      const input = JSON.stringify({ session_id: 's', cwd: '/x', tool_name: 'Bash', tool_input: { command } })
      assert.ok(input.length > 400_000)
      const start = performance.now()
      const out = spawnSync(sh, [SCRIPT], { input, env, encoding: 'utf8', timeout: 10_000 })
      const took = performance.now() - start
      assert.equal(out.status, 0, `${sh}: ${String(out.error)}`)
      assert.ok(took < 1000, `${sh} took ${took.toFixed(0)} ms`)
    }
  }
})

test("under Codex the project's role files are role signs for the fail-open line", () => {
  fs.writeFileSync(path.join(REPO, 'AGENTS.md'), 'Build with cargo.\n')
  fs.mkdirSync(path.join(REPO, '.codex', 'agents'), { recursive: true })
  fs.writeFileSync(path.join(REPO, '.codex', 'agents', 'dev.toml'), '')
  assert.deepEqual(run('gh pr comment 7 -b ok'), { code: 0, stdout: '' })
  assert.ok(human(run('gh pr comment 7 -b ok', { PLUGIN_ROOT: '/p' }).stdout).startsWith(ABSENT))
})

test('a binary that fails is said and lets the command through', () => {
  cache('exit 3')
  const failed = run('gh pr review 7 --approve')
  assert.equal(failed.code, 0)
  assert.equal(human(failed.stdout), `craft: could not check this PR reply for a re-review of its fix commits: the craft binary ${VERSION} failed.`)
})

test('CRAFT_BIN runs a local build; a path with a quote is escaped in the notice', () => {
  const local = path.join(HOME, 'my"craft')
  assert.match(human(run('gh pr comment 7', { CRAFT_BIN: local }).stdout), /not on this machine yet \(.*my"craft\)/)
  fs.writeFileSync(local, '#!/bin/sh\nprintf local\n', { mode: 0o755 })
  assert.equal(run('gh pr comment 7', { CRAFT_BIN: local }).stdout, 'local\n')
})

test('it carries the plugin version on the line release-please moves, beside the Agent hook, with time for two GitHub calls', () => {
  const lines = fs
    .readFileSync(SCRIPT, 'utf8')
    .split('\n')
    .filter(l => l.includes('x-release-please-version'))
  assert.deepEqual(lines, [`version=${VERSION} # x-release-please-version`])
  const extra = JSON.parse(fs.readFileSync(path.join(ROOT, 'release-please-config.json'), 'utf8')).packages['.']['extra-files']
  assert.ok(extra.some((/** @type {{ type: string, path: string }} */ f) => f.type === 'generic' && f.path === 'integrations/shared/pr-reply-hook.sh'))
  assert.equal(prReply().timeout, 30)
  /** @type {{ matcher?: string }[]} */
  const pre = HOOKS.hooks.PreToolUse
  assert.deepEqual(
    pre.map(g => g.matcher),
    ['Agent', 'Bash'],
  )
  assert.ok(fs.statSync(SCRIPT).mode & 0o111, 'executable')
})
