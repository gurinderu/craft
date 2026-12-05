// integrations/opencode/install.sh run over a throwaway checkout and opencode tree, with a fake npm on PATH that logs
// its argv: what it links, what it removes on an upgrade, and when it reinstalls the plugin's dependencies.
import { afterEach, beforeEach, test } from 'vitest'
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { execFileSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { writeExecutable } from './write-executable.mjs'

const INSTALL = path.resolve(import.meta.dirname, '../..', 'integrations', 'opencode', 'install.sh')
// A run's deadline catches a hung install (a FIFO read), not a slow one: a loaded host takes seconds per run.
const INSTALL_DEADLINE_MS = 30_000
// The fake npm: logs its argv, and `ci --prefix <dir>` lays out an installed tree there as npm would.
const FAKE_NPM = `#!/bin/sh
echo "$*" >> "$NPM_LOG"
[ "$1" = ci ] && [ "$2" = --prefix ] && mkdir -p "$3/node_modules/@opencode-ai/plugin" && echo '{}' > "$3/node_modules/.package-lock.json"
exit 0
`

/** @type {{ dir: string, repo: string, oc: string, project: string, log: string, bin: string }} */
let at

/** @param {string} file @param {string} [text] */
const put = (file, text = 'x\n') => {
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file, text)
}

beforeEach(() => {
  const dir = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-oc-install-')))
  const repo = path.join(dir, 'repo')
  const oc = path.join(repo, 'integrations', 'opencode')
  at = { dir, repo, oc, project: path.join(dir, 'project'), log: path.join(dir, 'npm.log'), bin: path.join(dir, 'bin') }
  put(path.join(oc, 'install.sh'), fs.readFileSync(INSTALL, 'utf8'))
  for (const f of ['agents/review-task.md', 'commands/craft-review.md', 'plugin/index.ts', 'plugin/package-lock.json']) put(path.join(oc, f))
  for (const s of ['tdd', 'codex-review', 'codex-triage', 'codex-audit', 'audit', 'craft']) put(path.join(repo, 'skills', s, 'SKILL.md'))
  put(path.join(oc, 'skills', 'craft', 'SKILL.md'))
  fs.mkdirSync(at.project)
  fs.mkdirSync(at.bin)
  writeExecutable(path.join(at.bin, 'npm'), FAKE_NPM)
})
afterEach(() => fs.rmSync(at.dir, { recursive: true, force: true }))

/** @param {string} [script] @param {string} [scope] */
const install = (script = path.join(at.oc, 'install.sh'), scope = '--project') =>
  execFileSync('bash', [script, scope], {
    cwd: at.project,
    env: { ...process.env, PATH: `${at.bin}:${process.env['PATH']}`, NPM_LOG: at.log, XDG_CONFIG_HOME: path.join(at.dir, 'config'), CRAFT_ROOT: at.project },
    stdio: 'pipe',
    timeout: INSTALL_DEADLINE_MS,
  })
const npmRuns = () => (fs.existsSync(at.log) ? fs.readFileSync(at.log, 'utf8').trim().split('\n') : [])
/** @param {string} rel */
const linkOf = rel => {
  const p = path.join(at.project, '.opencode', rel)
  return fs.lstatSync(p, { throwIfNoEntry: false })?.isSymbolicLink() ? fs.readlinkSync(p) : null
}
/** @param {string} rel @param {string} target */
const preLink = (rel, target) => {
  const p = path.join(at.project, '.opencode', rel)
  fs.mkdirSync(path.dirname(p), { recursive: true })
  fs.symlinkSync(target, p)
}
/** The lockfile moved by a pull: newer than the installed tree. */
const pull = () => {
  const later = new Date(Date.now() + 60_000)
  fs.utimesSync(path.join(at.oc, 'plugin', 'package-lock.json'), later, later)
}

const lenses = ['rust-architecture-reviewer', 'rust-miri', 'rust-reviewer', 'rust-security-scanner']
const source = '---\ntools:\n  "*_*": false\n---\n\nOriginal body.\n'
const mask = Number.parseInt(execFileSync('sh', ['-c', 'umask'], { encoding: 'utf8' }), 8)
/** @param {string} repo @param {string} [text] */
const rendered = (repo, text = source) =>
  text.replace('\n---\n', `\npermission:\n  external_directory:\n    '${repo.replaceAll("'", "''")}/skills/**': allow\n---\n`)
/** @param {string} id @param {string} text @param {number | null} [mode] */
const registration = (id, text, mode = 0o644 & ~mask) =>
  `../.craft-rendered-${id}-${createHash('sha256').update(text).digest('hex')}${mode === null ? '' : `-m${mode.toString(8).padStart(3, '0')}`}.md`

/** @param {string} text */
const quote = text => `'${text.replaceAll("'", "'\\''")}'`
/** Inject at the real command boundary, retaining the host's command for the other calls. @param {string} command @param {string} body */
function intercept(command, body) {
  const real = execFileSync('sh', ['-c', `command -v ${command}`], { encoding: 'utf8' }).trim()
  writeExecutable(path.join(at.bin, command), `#!/bin/sh\nreal=${quote(real)}\n${body}\nexec "$real" "$@"\n`)
}

/** @param {string} kind @param {string} out @param {string} external */
function occupyRender(kind, out, external) {
  if (kind === 'symlink') fs.symlinkSync(external, out)
  if (kind === 'hardlink') fs.linkSync(external, out)
  if (kind === 'fifo') execFileSync('mkfifo', [out])
  if (kind === 'large') put(out, 'x'.repeat(1024 * 1024))
  if (kind === 'directory') fs.mkdirSync(out)
}

/** An install that keeps agent registrations it would change and names the owner's transition (#828). @param {() => unknown} run @param {string[]} kept */
function keeps(run, kept) {
  assert.throws(run, (/** @type {{ status: number, stderr: Buffer }} */ error) => {
    const text = error.stderr.toString()
    assert.equal(error.status, 1, text)
    assert.ok(text.includes(`Kept ${kept.length} agent registration`), text)
    for (const rel of kept) assert.ok(text.includes(`/${rel}\n`), `${rel} named: ${text}`)
    assert.match(text, /remove each one, then rerun install\.sh/)
    return true
  })
}
/** @param {string} config */
const stages = config => fs.readdirSync(config).filter(name => name.startsWith('.craft-render.'))

test.each(['--global', '--project'])('%s renders only the installed skills allowance after the lens closures, including on upgrade', scope => {
  const dest = path.join(scope === '--global' ? path.join(at.dir, 'config/opencode') : path.join(at.project, '.opencode'), 'agents')
  fs.mkdirSync(dest, { recursive: true })
  for (const id of lenses) {
    const file = path.join(at.oc, 'agents', `${id}.md`)
    put(file, source + id + '\n')
    fs.symlinkSync(file, path.join(dest, `${id}.md`))
  }
  const alias = path.join(at.dir, 'alias')
  fs.symlinkSync(at.repo, alias)
  const run = () => install(path.join(alias, 'integrations/opencode/install.sh'), scope)
  keeps(
    run,
    lenses.map(id => `agents/${id}.md`),
  )
  for (const id of lenses) {
    assert.equal(fs.readlinkSync(path.join(dest, `${id}.md`)), path.join(at.oc, 'agents', `${id}.md`), 'an earlier raw link is kept')
    fs.unlinkSync(path.join(dest, `${id}.md`))
  }
  run()
  for (const id of lenses) {
    const original = source + id + '\n'
    const expected = rendered(at.repo, original)
    assert.equal(fs.readFileSync(path.join(dest, `${id}.md`), 'utf8'), expected)
    assert.equal(fs.readlinkSync(path.join(dest, `${id}.md`)), registration(id, expected))
    assert.equal(fs.readFileSync(path.join(at.oc, 'agents', `${id}.md`), 'utf8'), original)
  }
  const custom = path.join(dest, 'rust-miri.md')
  fs.unlinkSync(custom)
  put(custom, 'Custom agent')
  const customLink = path.join(dest, 'rust-reviewer.md')
  fs.unlinkSync(customLink)
  const lookalike = path.join(at.dir, 'other/integrations/opencode/.installed-agents/rust-reviewer.md')
  put(lookalike, 'Custom link target')
  fs.symlinkSync(lookalike, customLink)
  const remapped = path.join(dest, 'rust-security-scanner.md')
  fs.unlinkSync(remapped)
  fs.symlinkSync(path.join(at.oc, 'agents/rust-miri.md'), remapped)
  const revised = source.replace('Original body.', 'Revised architecture.')
  put(path.join(at.oc, 'agents/rust-architecture-reviewer.md'), revised)
  const architecture = path.join(dest, 'rust-architecture-reviewer.md')
  const before = fs.readlinkSync(architecture)
  keeps(run, ['agents/rust-architecture-reviewer.md'])
  assert.equal(fs.readlinkSync(architecture), before)
  fs.unlinkSync(architecture)
  run()
  assert.equal(fs.readFileSync(architecture, 'utf8'), rendered(at.repo, revised))
  assert.equal(fs.readlinkSync(customLink), lookalike)
  assert.equal(fs.readlinkSync(remapped), path.join(at.oc, 'agents/rust-miri.md'))
  assert.equal(fs.readFileSync(custom, 'utf8'), 'Custom agent')
  assert.equal(fs.realpathSync(path.join(dest, 'review-task.md')), path.join(at.oc, 'agents/review-task.md'))
})

test.each(['present', 'removed'])('replacement install keeps raw and rendered lens links with the old checkout %s until their owner removes them', old => {
  for (const id of lenses) put(path.join(at.oc, 'agents', `${id}.md`), source)
  const next = path.join(at.dir, 'replacement checkout')
  fs.cpSync(at.repo, next, { recursive: true })
  install()
  // Both earlier installer formats; the remaining registrations exercise config-local renders.
  const legacy = path.join(at.oc, '.installed-agents/rust-reviewer.md')
  put(legacy, rendered(at.repo))
  fs.unlinkSync(path.join(at.project, '.opencode/agents/rust-reviewer.md'))
  preLink('agents/rust-reviewer.md', legacy)
  const raw = 'agents/rust-miri.md'
  fs.unlinkSync(path.join(at.project, '.opencode', raw))
  preLink(raw, path.join(at.oc, raw))
  if (old === 'removed') fs.rmSync(at.repo, { recursive: true })
  const adapter = path.join(next, 'integrations/opencode')
  const agents = [...lenses, 'review-task']
  const before = agents.map(id => linkOf(`agents/${id}.md`))
  keeps(
    () => install(path.join(adapter, 'install.sh')),
    agents.map(id => `agents/${id}.md`),
  )
  assert.deepEqual(
    agents.map(id => linkOf(`agents/${id}.md`)),
    before,
  )
  for (const id of agents) fs.unlinkSync(path.join(at.project, '.opencode/agents', `${id}.md`))
  install(path.join(adapter, 'install.sh'))
  assert.equal(linkOf('agents/review-task.md'), path.join(adapter, 'agents/review-task.md'))
  for (const id of lenses) {
    const rel = `agents/${id}.md`
    assert.equal(linkOf(rel), registration(id, rendered(next)))
    assert.equal(fs.readFileSync(path.join(at.project, '.opencode', rel), 'utf8'), rendered(next))
  }
})

test('reinstall recreates a missing config-local render', () => {
  const rel = 'agents/rust-reviewer.md'
  put(path.join(at.oc, rel), source)
  install()
  const dst = path.join(at.project, '.opencode', rel)
  fs.unlinkSync(fs.realpathSync(dst))
  install()
  assert.equal(fs.readFileSync(dst, 'utf8'), rendered(at.repo))
})

test('a non-craft plugin entry does not establish ownership of its sibling agents', () => {
  const rel = 'agents/rust-miri.md'
  const other = path.join(at.dir, 'other')
  put(path.join(at.oc, rel), source)
  preLink('plugins/craft-rust.ts', path.join(other, 'plugin/index.ts'))
  preLink(rel, path.join(other, rel))
  install()
  assert.equal(linkOf(rel), path.join(other, rel))
})

test.each(['*', '?', '[x]', '{a,b}', '(a|b)', '\\', '\u0085', '\u2028', '\u2029', '\nline'])(
  'a nonliteral checkout path (%j) gets no permission rule',
  token => {
    put(path.join(at.oc, 'agents/rust-reviewer.md'), source)
    const unsafe = path.join(at.dir, 'craft' + token)
    fs.renameSync(at.repo, unsafe)
    install(path.join(unsafe, 'integrations/opencode/install.sh'))
    assert.equal(fs.readFileSync(path.join(at.project, '.opencode/agents/rust-reviewer.md'), 'utf8'), source)
  },
)

test('a Unicode checkout containing an apostrophe has one YAML-quoted literal resource', () => {
  put(path.join(at.oc, 'agents/rust-reviewer.md'), source)
  const literal = path.join(at.dir, "Ольга's dépôt")
  fs.renameSync(at.repo, literal)
  install(path.join(literal, 'integrations/opencode/install.sh'))
  assert.equal(fs.readFileSync(path.join(at.project, '.opencode/agents/rust-reviewer.md'), 'utf8'), rendered(literal))
})

test('a failed render leaves the working registration and its full contents in place', () => {
  const rel = 'agents/rust-reviewer.md'
  put(path.join(at.oc, rel), source)
  install()
  const before = linkOf(rel)
  put(path.join(at.oc, rel), '---\ntools: {}\n')
  assert.throws(() => install(), { status: 1 })
  assert.equal(linkOf(rel), before)
  assert.equal(fs.readFileSync(path.join(at.project, '.opencode', rel), 'utf8'), rendered(at.repo))
})

test('a header-only consumer edit to the rendered file survives an updated source', () => {
  const rel = 'agents/rust-miri.md'
  put(path.join(at.oc, rel), source)
  install()
  const custom = rendered(at.repo).replace(': allow', ': ask')
  const file = path.join(at.project, '.opencode', rel)
  put(file, custom)
  put(path.join(at.oc, rel), source + 'Updated.\n')
  install()
  assert.equal(fs.readFileSync(file, 'utf8'), custom)
})

test.each(lenses.flatMap(id => [0o644, 0o640, 0o600].map(mode => ({ id, mode }))))('shares only source read permissions ($id mode $mode)', ({ id, mode }) => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  fs.chmodSync(path.join(at.oc, rel), mode)
  install()
  const mask = Number.parseInt(execFileSync('sh', ['-c', 'umask'], { encoding: 'utf8' }), 8)
  assert.equal(fs.statSync(path.join(at.project, '.opencode', rel)).mode & 0o777, mode & ~mask)
})

test.each(['.opencode', '.opencode/agents'])('refuses a redirected output directory %s before writing into it', dir => {
  const outside = path.join(at.dir, 'outside')
  fs.mkdirSync(outside)
  put(path.join(at.oc, 'agents/rust-reviewer.md'), source)
  fs.mkdirSync(path.dirname(path.join(at.project, dir)), { recursive: true })
  fs.symlinkSync(outside, path.join(at.project, dir))
  assert.throws(() => install(), { status: 1 })
  assert.deepEqual(fs.readdirSync(outside), [])
})

test('keeps a custom registration put in place during rendering, including through cleanup', () => {
  const rel = 'agents/rust-reviewer.md'
  put(path.join(at.oc, rel), source)
  preLink(rel, path.join(at.oc, rel))
  const custom = path.join(at.oc, 'agents/review-task.md')
  const awk = execFileSync('sh', ['-c', 'command -v awk'], { encoding: 'utf8' }).trim()
  writeExecutable(path.join(at.bin, 'awk'), `#!/bin/sh\nln -sfn '${custom}' '${path.join(at.project, '.opencode', rel)}'\nexec '${awk}' "$@"\n`)
  install()
  assert.equal(linkOf(rel), custom)
})

test('renaming a shipped lens keeps its managed registration for its owner and links the new source', () => {
  const original = 'agents/rust-miri.md'
  const replacement = 'agents/renamed.md'
  put(path.join(at.oc, original), source)
  install()
  const before = linkOf(original)
  fs.renameSync(path.join(at.oc, original), path.join(at.oc, replacement))
  keeps(() => install(), [original])
  assert.equal(linkOf(original), before)
  assert.equal(linkOf(replacement), path.join(at.oc, replacement))
})

test.each(lenses)('%s tightening after removal publishes a distinct inode and preserves an external hard link', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  fs.chmodSync(path.join(at.oc, rel), 0o644)
  install()
  const file = path.join(at.project, '.opencode', rel)
  const old = fs.realpathSync(file)
  const before = fs.statSync(old)
  const external = path.join(at.dir, 'external.md')
  fs.linkSync(old, external)
  fs.chmodSync(path.join(at.oc, rel), 0o600)
  keeps(() => install(), [rel])
  assert.equal(fs.realpathSync(file), old)
  assert.equal(fs.statSync(external).mode, before.mode)
  fs.unlinkSync(file)
  install()
  assert.notEqual(fs.realpathSync(file), old)
  assert.notEqual(fs.statSync(file).ino, before.ino)
  assert.equal(fs.statSync(file).mode & 0o777, 0o600)
  assert.equal(fs.statSync(old).ino, before.ino)
  assert.equal(fs.statSync(external).mode, before.mode)
  assert.equal(fs.readFileSync(external, 'utf8'), rendered(at.repo))
  const after = fs.statSync(file)
  install()
  assert.equal(fs.statSync(file).ino, after.ino)
  fs.chmodSync(path.join(at.oc, rel), 0o644)
  install()
  assert.equal(fs.statSync(file).mode & 0o777, 0o600, 'a later source widening keeps the stricter registration')
})

test.each(lenses)('%s keeps a consumer edit made just after comparing the published render', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  install()
  const file = path.join(at.project, '.opencode', rel)
  const old = fs.realpathSync(file)
  const custom = rendered(at.repo).replace(': allow', ': ask')
  const marker = path.join(at.dir, 'compared')
  fs.chmodSync(path.join(at.oc, rel), 0o600)
  intercept('cmp', `"$real" "$@" || exit $?\nprintf %s ${quote(custom)} > ${quote(old)}\ntouch ${quote(marker)}\nexit 0`)
  install()
  assert.ok(fs.existsSync(marker), 'the edit injection ran')
  assert.equal(fs.readFileSync(old, 'utf8'), custom)
  assert.equal(fs.realpathSync(file), old, 'the ownership recheck preserves the edited registration')
})

test.each(['--project', '--global'])('%s keeps current hash-only renders and their stricter destination modes', scope => {
  const config = scope === '--project' ? path.join(at.project, '.opencode') : path.join(at.dir, 'config/opencode')
  const folder = path.join(config, 'agents')
  fs.mkdirSync(folder, { recursive: true })
  for (const id of lenses) {
    put(path.join(at.oc, 'agents', `${id}.md`), source)
    const target = registration(id, rendered(at.repo), null)
    put(path.resolve(folder, target), rendered(at.repo))
    fs.chmodSync(path.resolve(folder, target), 0o400)
    fs.symlinkSync(target, path.join(folder, `${id}.md`))
  }
  install(undefined, scope)
  install(undefined, scope)
  for (const id of lenses) {
    const file = path.join(folder, `${id}.md`)
    assert.equal(fs.readlinkSync(file), registration(id, rendered(at.repo), null))
    assert.equal(fs.statSync(file).mode & 0o777, 0o400)
    assert.equal(fs.readFileSync(file, 'utf8'), rendered(at.repo))
  }
  assert.deepEqual(
    fs.readdirSync(config).filter(name => /-m[0-7]{3}\.md$/.test(name)),
    [],
    'no unused mode-qualified render',
  )
})

test.each(lenses)('%s keeps a hash-only registration this install would tighten and names it', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  const folder = path.join(at.project, '.opencode/agents')
  fs.mkdirSync(folder, { recursive: true })
  const target = registration(id, rendered(at.repo), null)
  put(path.resolve(folder, target), rendered(at.repo))
  fs.chmodSync(path.resolve(folder, target), 0o644)
  fs.symlinkSync(target, path.join(folder, `${id}.md`))
  const wrapper = path.join(at.dir, 'tighten.sh')
  put(wrapper, `umask 077\nexec bash ${quote(path.join(at.oc, 'install.sh'))} "$@"\n`)
  keeps(() => install(wrapper), [rel])
  assert.equal(linkOf(rel), target)
  assert.equal(fs.statSync(path.join(folder, `${id}.md`)).mode & 0o777, 0o644)
})

test.each(lenses)('%s keeps a consumer save made between the ownership check and the comparison', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  install()
  const file = path.join(at.project, '.opencode', rel)
  put(path.join(at.oc, rel), source + 'Updated.\n')
  const count = path.join(at.dir, 'readlinks')
  const rm = execFileSync('sh', ['-c', 'command -v rm'], { encoding: 'utf8' }).trim()
  intercept(
    'readlink',
    `if [ "$1" = ${quote(`${id}.md`)} ]; then echo >> ${quote(count)}; if [ "$(wc -l < ${quote(count)})" -eq 2 ]; then ${quote(rm)} ${quote(file)}; printf 'Consumer save\\n' > ${quote(file)}; fi; fi`,
  )
  const output = install().toString()
  assert.equal(fs.readFileSync(count, 'utf8').split('\n').length - 1, 2, 'the save landed between the two reads')
  assert.equal(fs.readFileSync(file, 'utf8'), 'Consumer save\n')
  assert.doesNotMatch(output, /Kept/)
})

test('a dropped lens keeps its raw link into this or the previous checkout for its owner', () => {
  put(path.join(at.oc, 'agents/rust-reviewer.md'), source)
  const previous = path.join(at.dir, 'previous/integrations/opencode')
  preLink('plugins/craft-rust.ts', path.join(previous, 'plugin/index.ts'))
  preLink('agents/rust-former.md', path.join(at.oc, 'agents/rust-former.md'))
  preLink('agents/rust-older.md', path.join(previous, 'agents/rust-older.md'))
  keeps(() => install(), ['agents/rust-former.md', 'agents/rust-older.md'])
  assert.equal(linkOf('agents/rust-former.md'), path.join(at.oc, 'agents/rust-former.md'))
  assert.equal(linkOf('agents/rust-older.md'), path.join(previous, 'agents/rust-older.md'))
})

test("review-task keeps a consumer's own link and a link into another checkout, and names only craft's", () => {
  const own = path.join(at.dir, 'my-task.md')
  put(own)
  preLink('agents/review-task.md', own)
  const wrapper = path.join(at.dir, 'both.sh')
  put(wrapper, `exec bash ${quote(path.join(at.oc, 'install.sh'))} "$@" 2>&1\n`)
  const output = install(wrapper).toString()
  assert.ok(output.includes(`! keeping custom agent link ./agents/review-task.md\n`), output)
  assert.match(output, /Done\./)
  assert.equal(linkOf('agents/review-task.md'), own)
  fs.unlinkSync(path.join(at.project, '.opencode/agents/review-task.md'))
  const previous = path.join(at.dir, 'previous/integrations/opencode')
  fs.unlinkSync(path.join(at.project, '.opencode/plugins/craft-rust.ts'))
  preLink('plugins/craft-rust.ts', path.join(previous, 'plugin/index.ts'))
  preLink('agents/review-task.md', path.join(previous, 'agents/review-task.md'))
  keeps(() => install(), ['agents/review-task.md'])
  assert.equal(linkOf('agents/review-task.md'), path.join(previous, 'agents/review-task.md'))
})

test('review-task linked by another spelling of this checkout is current; one at another file of it is named', () => {
  const alias = path.join(at.dir, 'alias')
  fs.symlinkSync(at.repo, alias)
  preLink('agents/review-task.md', path.join(alias, 'integrations/opencode/agents/review-task.md'))
  install()
  assert.equal(linkOf('agents/review-task.md'), path.join(alias, 'integrations/opencode/agents/review-task.md'))
  fs.unlinkSync(path.join(at.project, '.opencode/agents/review-task.md'))
  preLink('agents/review-task.md', path.join(at.oc, 'commands/craft-review.md'))
  keeps(() => install(), ['agents/review-task.md'])
  assert.equal(linkOf('agents/review-task.md'), path.join(at.oc, 'commands/craft-review.md'))
})

test('a dropped lens keeps its .installed-agents registration for its owner', () => {
  put(path.join(at.oc, 'agents/rust-reviewer.md'), source)
  const former = path.join(at.oc, '.installed-agents/rust-former.md')
  put(former, rendered(at.repo))
  preLink('agents/rust-former.md', former)
  keeps(() => install(), ['agents/rust-former.md'])
  assert.equal(linkOf('agents/rust-former.md'), former)
})

test.each(lenses)('%s permission tightening also respects the install umask', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  install()
  const before = linkOf(rel)
  const wrapper = path.join(at.dir, 'tighten.sh')
  put(wrapper, `umask 077\nexec bash ${quote(path.join(at.oc, 'install.sh'))} "$@"\n`)
  keeps(() => install(wrapper), [rel])
  assert.equal(linkOf(rel), before)
  fs.unlinkSync(path.join(at.project, '.opencode', rel))
  install(wrapper)
  assert.notEqual(linkOf(rel), before)
  assert.equal(fs.statSync(path.join(at.project, '.opencode', rel)).mode & 0o777, 0o600)
  install(wrapper)
})

for (const fault of ['ln', 'interrupt']) {
  test.each(lenses)(`%s leaves no registration or staging behind on ${fault} failure of the first registration`, id => {
    const rel = `agents/${id}.md`
    put(path.join(at.oc, rel), source)
    const stop = fault === 'interrupt' ? 'kill -TERM "$PPID"; exit 143' : 'exit 28'
    intercept('ln', `case "$*" in *' ${id}.md') ${stop} ;; esac`)
    assert.throws(() => install(), { status: fault === 'interrupt' ? 143 : 1 })
    assert.equal(linkOf(rel), null)
    assert.deepEqual(stages(path.join(at.project, '.opencode')), [])
    fs.unlinkSync(path.join(at.bin, 'ln'))
    install()
    assert.equal(fs.readFileSync(path.join(at.project, '.opencode', rel), 'utf8'), rendered(at.repo))
  })
}

for (const kind of ['file', 'directory']) {
  test.each(lenses)(`%s first registration keeps a consumer ${kind} saved just before it is created`, id => {
    const rel = `agents/${id}.md`
    put(path.join(at.oc, rel), source)
    const file = path.join(at.project, '.opencode', rel)
    const save = kind === 'file' ? `printf 'Consumer save\\n' > ${quote(file)}\nchmod 600 ${quote(file)}` : `mkdir ${quote(file)}`
    intercept('ln', `case "$*" in *' ${id}.md') ${save} ;; esac`)
    install()
    if (kind === 'file') {
      assert.equal(fs.readFileSync(file, 'utf8'), 'Consumer save\n')
      assert.equal(fs.statSync(file).mode & 0o777, 0o600)
    } else assert.deepEqual(fs.readdirSync(file), [], 'the link the directory took is removed')
    assert.equal(linkOf(rel), null)
  })
}

test.each(lenses)('%s update keeps a consumer save made while rendering and never writes the name', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  install()
  const file = path.join(at.project, '.opencode', rel)
  put(path.join(at.oc, rel), source + 'Updated.\n')
  const rm = execFileSync('sh', ['-c', 'command -v rm'], { encoding: 'utf8' }).trim()
  intercept('awk', `${quote(rm)} ${quote(file)}\nprintf 'Consumer save\\n' > ${quote(file)}\nchmod 600 ${quote(file)}`)
  for (const command of ['ln', 'mv', 'rm']) intercept(command, `case "$*" in *${id}.md*) exit 31 ;; esac`)
  install()
  assert.equal(fs.readFileSync(file, 'utf8'), 'Consumer save\n')
  assert.equal(fs.statSync(file).mode & 0o777, 0o600)
})

test.each(lenses)('%s update that needs a new registration keeps the old one readable and names the transition', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  install()
  const file = path.join(at.project, '.opencode', rel)
  const before = linkOf(rel)
  const revised = source + 'Updated.\n'
  put(path.join(at.oc, rel), revised)
  keeps(() => install(), [rel])
  assert.equal(linkOf(rel), before)
  assert.equal(fs.readFileSync(file, 'utf8'), rendered(at.repo))
  assert.deepEqual(stages(path.join(at.project, '.opencode')), [])
  fs.unlinkSync(file)
  install()
  assert.equal(linkOf(rel), registration(id, rendered(at.repo, revised)))
  assert.equal(fs.readFileSync(file, 'utf8'), rendered(at.repo, revised))
  install()
})

test('a preoccupied rendered filename cannot redirect publication', () => {
  const rel = 'agents/rust-reviewer.md'
  put(path.join(at.oc, rel), source)
  const outside = path.join(at.dir, 'elsewhere')
  fs.mkdirSync(outside)
  const out = path.basename(registration('rust-reviewer', rendered(at.repo)))
  preLink(out, outside)
  assert.throws(() => install(), { status: 1 })
  assert.deepEqual(fs.readdirSync(outside), [])
  assert.equal(linkOf(rel), null)
})

test.each(lenses)('%s refuses occupied render paths without changing external bytes or permissions', id => {
  put(path.join(at.oc, 'agents', `${id}.md`), source)
  const config = path.join(at.project, '.opencode')
  fs.mkdirSync(config)
  const external = path.join(at.dir, 'external')
  for (const mode of [null, 0o644 & ~mask]) {
    const out = path.join(config, path.basename(registration(id, rendered(at.repo), mode)))
    for (const kind of ['symlink', 'hardlink', 'fifo', 'large', 'directory']) {
      const bytes = kind === 'symlink' ? rendered(at.repo) : 'Consumer bytes\n'
      put(external, bytes)
      fs.chmodSync(external, 0o600)
      occupyRender(kind, out, external)
      assert.throws(() => install(), { status: 1 }, `${kind} ${mode}: refusal, not a hung read`)
      assert.equal(fs.readFileSync(external, 'utf8'), bytes)
      assert.equal(fs.statSync(external).mode & 0o777, 0o600)
      assert.equal(linkOf(`agents/${id}.md`), null)
      fs.rmSync(out, { recursive: true })
    }
  }
})

test.each(lenses)('%s preserves an unregistered hash-only destination mode', id => {
  put(path.join(at.oc, 'agents', `${id}.md`), source)
  const old = path.join(at.project, '.opencode', path.basename(registration(id, rendered(at.repo), null)))
  put(old, rendered(at.repo))
  fs.chmodSync(old, 0o400)
  install()
  assert.equal(linkOf(`agents/${id}.md`), registration(id, rendered(at.repo), 0o400))
  assert.equal(fs.statSync(old).mode & 0o777, 0o400)
})

test.each(lenses)('%s keeps malformed mode-qualified consumer registrations', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  const folder = path.join(at.project, '.opencode/agents')
  fs.mkdirSync(folder, { recursive: true })
  const file = path.join(folder, `${id}.md`)
  for (const suffix of ['-m777', '-m0644', '-m600-extra']) {
    const target = registration(id, rendered(at.repo), null).replace(/\.md$/, `${suffix}.md`)
    put(path.resolve(folder, target), rendered(at.repo))
    fs.symlinkSync(target, file)
    install()
    assert.equal(fs.readlinkSync(file), target)
    fs.unlinkSync(file)
  }
})

test.each(lenses)('%s follows strictly decreasing existing modes to owner-read-only without mutating any inode', id => {
  put(path.join(at.oc, 'agents', `${id}.md`), source)
  const config = path.join(at.project, '.opencode')
  // Each occupied name has been made stricter by the consumer; the final readable mode is vacant.
  const modes = [0o644, 0o640, 0o600]
  const files = modes.map((mode, index) => {
    const file = path.join(config, path.basename(registration(id, rendered(at.repo), mode)))
    put(file, rendered(at.repo))
    fs.chmodSync(file, modes[index + 1] ?? 0o400)
    return { file, before: fs.statSync(file) }
  })
  try {
    install()
    assert.equal(linkOf(`agents/${id}.md`), registration(id, rendered(at.repo), 0o400))
    assert.equal(fs.statSync(path.join(config, 'agents', `${id}.md`)).mode & 0o777, 0o400)
    for (const { file, before } of files) {
      assert.equal(fs.statSync(file).ino, before.ino)
      assert.equal(fs.statSync(file).mode, before.mode)
    }
  } finally {
    for (const { file } of files) fs.chmodSync(file, 0o600)
  }
})

test.each(lenses)('%s refuses a mode-qualified destination whose permissions were widened', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  fs.chmodSync(path.join(at.oc, rel), 0o600)
  const out = path.join(at.project, '.opencode', path.basename(registration(id, rendered(at.repo), 0o600)))
  put(out, rendered(at.repo))
  fs.chmodSync(out, 0o644)
  assert.throws(() => install(), { status: 1 })
  assert.equal(fs.statSync(out).mode & 0o777, 0o644)
  assert.equal(linkOf(rel), null)
})

test.each(lenses)('%s refuses a render occupied immediately before publication', id => {
  const rel = `agents/${id}.md`
  put(path.join(at.oc, rel), source)
  install()
  const before = linkOf(rel)
  const revised = source + 'Updated.\n'
  put(path.join(at.oc, rel), revised)
  const out = path.join(at.project, '.opencode', path.basename(registration(id, rendered(at.repo, revised))))
  const external = path.join(at.dir, 'external')
  put(external, 'Consumer bytes\n')
  const ln = execFileSync('sh', ['-c', 'command -v ln'], { encoding: 'utf8' }).trim()
  for (const command of ['ln', 'mv']) intercept(command, `case "$*" in *' ..') ${quote(ln)} ${quote(external)} ${quote(out)} || exit $? ;; esac`)
  assert.throws(() => install(), { status: 1 })
  assert.equal(fs.readFileSync(out, 'utf8'), 'Consumer bytes\n')
  assert.equal(fs.statSync(out).ino, fs.statSync(external).ino)
  assert.equal(linkOf(rel), before)
  assert.equal(fs.readFileSync(path.join(at.project, '.opencode', rel), 'utf8'), rendered(at.repo))
})

test('current dependencies and a read-only source checkout need no source writes', () => {
  const rel = 'agents/rust-reviewer.md'
  put(path.join(at.oc, rel), source)
  fs.mkdirSync(path.join(at.oc, 'plugin/node_modules/@opencode-ai/plugin'), { recursive: true })
  fs.chmodSync(at.oc, 0o555)
  try {
    install()
    assert.equal(fs.readFileSync(path.join(at.project, '.opencode', rel), 'utf8'), rendered(at.repo))
    assert.equal(fs.existsSync(path.join(at.oc, '.installed-agents')), false)
    assert.deepEqual(npmRuns(), [])
  } finally {
    fs.chmodSync(at.oc, 0o755)
  }
})

test('a first install links each file and the plugin entry, leaves out the excluded skills, links the audit skill and the entry skill OpenCode carries, installs the production closure', () => {
  install()
  assert.equal(linkOf('skills/craft'), path.join(at.oc, 'skills', 'craft'), "OpenCode's own body, not the checkout's switch")
  assert.equal(linkOf('agents/review-task.md'), path.join(at.oc, 'agents', 'review-task.md'))
  assert.equal(linkOf('commands/craft-review.md'), path.join(at.oc, 'commands', 'craft-review.md'))
  assert.equal(linkOf('plugins/craft-rust.ts'), path.join(at.oc, 'plugin', 'index.ts'))
  assert.deepEqual(
    [linkOf('skills/tdd'), linkOf('skills/codex-review'), linkOf('skills/codex-triage'), linkOf('skills/codex-audit'), linkOf('skills/audit')],
    [path.join(at.repo, 'skills', 'tdd'), null, null, null, path.join(at.repo, 'skills', 'audit')],
  )
  assert.deepEqual(npmRuns(), [`ci --prefix ${path.join(at.oc, 'plugin')} --omit=dev --no-audit --no-fund`])
})

test('a rerun leaves a current tree alone and reinstalls one older than the lockfile, keeping a dev tree whole', () => {
  install()
  install()
  assert.equal(npmRuns().length, 1, 'the tree is current: npm is not run')
  pull()
  install()
  assert.match(npmRuns()[1] ?? '', /^ci --prefix \S+ --omit=dev /)
  fs.writeFileSync(path.join(at.oc, 'plugin', 'node_modules', '.package-lock.json'), '{"packages":{"node_modules/typescript":{"dev": true}}}')
  pull()
  install()
  assert.match(npmRuns()[2] ?? '', /^ci --prefix \S+ --no-audit --no-fund$/, 'a development tree keeps its dev dependencies')
})

test("an upgrade removes this checkout's stale links, keeps and names a stale agent, and touches no other link or file", () => {
  const elsewhere = path.join(at.dir, 'elsewhere.md')
  put(elsewhere)
  preLink('plugins/craft-rust', path.join(at.oc, 'plugin'))
  preLink('skills/codex-review', path.join(at.repo, 'skills', 'codex-review'))
  preLink('agents/gone.md', path.join(at.oc, 'agents', 'gone.md'))
  // The command renamed to /craft-review: the old link's target is gone (2.x has a built-in /review).
  preLink('commands/review.md', path.join(at.oc, 'commands', 'review.md'))
  preLink('agents/foreign.md', elsewhere)
  preLink('commands/dead-foreign.md', path.join(at.dir, 'nowhere.md'))
  put(path.join(at.project, '.opencode', 'skills', 'mine', 'SKILL.md'))
  keeps(() => install(), ['agents/gone.md'])
  assert.deepEqual([linkOf('plugins/craft-rust'), linkOf('skills/codex-review'), linkOf('commands/review.md')], [null, null, null])
  assert.equal(linkOf('agents/gone.md'), path.join(at.oc, 'agents', 'gone.md'))
  assert.equal(linkOf('agents/foreign.md'), elsewhere)
  assert.equal(linkOf('commands/dead-foreign.md'), path.join(at.dir, 'nowhere.md'))
  assert.ok(fs.existsSync(path.join(at.project, '.opencode', 'skills', 'mine', 'SKILL.md')))
  assert.equal(linkOf('agents/review-task.md'), path.join(at.oc, 'agents', 'review-task.md'))
})

test('a tree with no npm record (another installer) is left alone, and a dev tree without one keeps its dev packages', () => {
  const nm = path.join(at.oc, 'plugin', 'node_modules')
  fs.mkdirSync(path.join(nm, '@opencode-ai', 'plugin'), { recursive: true })
  pull()
  install()
  assert.deepEqual(npmRuns(), [], 'no npm record: not reinstalled over a tree that works')
  fs.rmSync(path.join(nm, '@opencode-ai'), { recursive: true })
  fs.mkdirSync(path.join(nm, 'typescript'))
  install()
  assert.match(npmRuns()[0] ?? '', /^ci --prefix \S+ --no-audit --no-fund$/, 'missing dependencies installed, the dev tree kept whole')
})

test("through a symlinked checkout path, stale links in either spelling are this checkout's", () => {
  const alias = path.join(at.dir, 'alias')
  fs.symlinkSync(at.repo, alias)
  preLink('plugins/craft-rust', path.join(at.oc, 'plugin'))
  preLink('skills/codex-review', path.join(alias, 'skills', 'codex-review'))
  install(path.join(alias, 'integrations', 'opencode', 'install.sh'))
  assert.deepEqual([linkOf('plugins/craft-rust'), linkOf('skills/codex-review')], [null, null])
  assert.equal(linkOf('plugins/craft-rust.ts'), path.join(alias, 'integrations', 'opencode', 'plugin', 'index.ts'))
})

test("links made through a symlinked checkout path are this checkout's when install.sh later runs from the real one", () => {
  const alias = path.join(at.dir, 'alias')
  fs.symlinkSync(at.repo, alias)
  preLink('plugins/craft-rust', path.join(alias, 'integrations', 'opencode', 'plugin'))
  preLink('agents/gone.md', path.join(alias, 'integrations', 'opencode', 'agents', 'gone.md'))
  keeps(() => install(), ['agents/gone.md'])
  assert.equal(linkOf('plugins/craft-rust'), null)
  assert.equal(linkOf('agents/gone.md'), path.join(alias, 'integrations', 'opencode', 'agents', 'gone.md'))
})

/** What install.sh printed on both streams. */
const both = () => {
  const wrapper = path.join(at.dir, 'both.sh')
  put(wrapper, `exec bash ${quote(path.join(at.oc, 'install.sh'))} "$@" 2>&1\n`)
  return install(wrapper).toString()
}
/** The stash directories a repoint left under `rel`. @param {string} rel */
const stashes = rel => fs.readdirSync(path.join(at.project, '.opencode', rel)).filter(name => name.startsWith('.craft-relink.'))

test("a consumer's own skill, command or plugin link is kept and named, as a regular file is (issue 602)", () => {
  const skill = path.join(at.dir, 'my-tdd')
  const command = path.join(at.dir, 'my-review.md')
  const plugin = path.join(at.dir, 'my-plugin.ts')
  fs.mkdirSync(skill)
  put(command)
  put(plugin)
  preLink('skills/tdd', skill)
  preLink('commands/craft-review.md', command)
  preLink('plugins/craft-rust.ts', plugin)
  const output = both()
  assert.deepEqual([linkOf('skills/tdd'), linkOf('commands/craft-review.md'), linkOf('plugins/craft-rust.ts')], [skill, command, plugin])
  for (const rel of ['skills/tdd', 'commands/craft-review.md', 'plugins/craft-rust.ts']) assert.ok(output.includes(`! keeping custom link ./${rel}\n`), output)
  assert.match(output, /Done\./)
  assert.equal(linkOf('skills/audit'), path.join(at.repo, 'skills', 'audit'), 'the other links are made as usual')
})

test("craft's own link into another spelling of this checkout or into the previous checkout is repointed, leaving nothing behind (issue 602)", () => {
  const alias = path.join(at.dir, 'alias')
  fs.symlinkSync(at.repo, alias)
  const previous = path.join(at.dir, 'previous')
  preLink('plugins/craft-rust.ts', path.join(previous, 'integrations/opencode/plugin/index.ts'))
  preLink('skills/tdd', path.join(previous, 'skills', 'tdd'))
  preLink('skills/audit', path.join(alias, 'skills', 'audit'))
  preLink('commands/craft-review.md', path.join(alias, 'integrations/opencode/commands/craft-review.md'))
  install()
  assert.deepEqual(
    [linkOf('plugins/craft-rust.ts'), linkOf('skills/tdd'), linkOf('skills/audit'), linkOf('commands/craft-review.md')],
    [
      path.join(at.oc, 'plugin', 'index.ts'),
      path.join(at.repo, 'skills', 'tdd'),
      path.join(at.repo, 'skills', 'audit'),
      path.join(at.oc, 'commands', 'craft-review.md'),
    ],
  )
  assert.deepEqual([...stashes('skills'), ...stashes('commands'), ...stashes('plugins')], [])
})

/** A craft link to repoint at commands/craft-review.md, through another spelling of this checkout. */
const repointable = () => {
  const alias = path.join(at.dir, 'alias')
  fs.symlinkSync(at.repo, alias)
  preLink('commands/craft-review.md', path.join(alias, 'integrations/opencode/commands/craft-review.md'))
  return path.join(at.project, '.opencode', 'commands', 'craft-review.md')
}

test('a save made between the ownership check and the repoint is kept (issue 602)', () => {
  const file = repointable()
  const once = path.join(at.dir, 'saved')
  // Whichever command first acts on the name: the save lands just before it does.
  const save = `if [ "$1" = ./commands/craft-review.md ] && [ ! -e ${quote(once)} ]; then : > ${quote(once)}; unlink "$1"; printf 'Consumer save\\n' > "$1"; fi`
  intercept('rm', save)
  intercept('mv', save)
  const output = both()
  assert.ok(fs.existsSync(once), 'the save landed')
  assert.equal(fs.readFileSync(file, 'utf8'), 'Consumer save\n')
  assert.ok(output.includes('! keeping ./commands/craft-review.md saved during installation'), output)
  assert.match(output, /Done\./)
  assert.deepEqual(stashes('commands'), [])
})

test.each(['file', 'directory'])('a %s saved under the name while craft relinks it is kept, and no link of craft is left in it (issue 602)', kind => {
  const file = repointable()
  const make = kind === 'file' ? `printf 'Consumer save\\n' > "$3"` : `mkdir "$3"`
  intercept('ln', `if [ "$1" = -s ] && [ "$3" = ./commands/craft-review.md ]; then ${make}; fi`)
  const output = both()
  if (kind === 'file') assert.equal(fs.readFileSync(file, 'utf8'), 'Consumer save\n')
  else assert.deepEqual(fs.readdirSync(file), [])
  assert.ok(output.includes('! keeping ./commands/craft-review.md saved during installation'), output)
  assert.match(output, /Done\./)
  assert.deepEqual(stashes('commands'), [])
})

test("a save made under a stale link's name before the stale pass removes it is kept (issue 602)", () => {
  preLink('skills/codex-review', path.join(at.repo, 'skills', 'codex-review'))
  const once = path.join(at.dir, 'saved')
  const save = `if [ "$1" = ./skills/codex-review ] && [ ! -e ${quote(once)} ]; then : > ${quote(once)}; unlink "$1"; mkdir "$1"; printf 'Mine\\n' > "$1/SKILL.md"; fi`
  intercept('rm', save)
  intercept('mv', save)
  const output = both()
  assert.ok(fs.existsSync(once), 'the save landed')
  assert.equal(fs.readFileSync(path.join(at.project, '.opencode/skills/codex-review/SKILL.md'), 'utf8'), 'Mine\n')
  assert.doesNotMatch(output, /codex-review \(stale\)/)
  assert.deepEqual(stashes('skills'), [])
})

test('a save landing while a refused entry is given back is not overwritten, and the refused entry is kept and named (issue 602)', () => {
  const file = repointable()
  const foreign = path.join(at.dir, 'foreign.md')
  put(foreign, 'foreign\n')
  const swapped = path.join(at.dir, 'swapped')
  const saved = path.join(at.dir, 'saved')
  const realLn = execFileSync('sh', ['-c', 'command -v ln'], { encoding: 'utf8' }).trim()
  const name = './commands/craft-review.md'
  // A foreign link swapped in after the ownership check, just before the take: the judge refuses it.
  const swap = `if [ "$1" = ${name} ] && [ ! -e ${quote(swapped)} ]; then : > ${quote(swapped)}; unlink "$1"; ${quote(realLn)} -s ${quote(foreign)} "$1"; fi`
  /** A save at the name landing just before whichever call gives the refused entry back. @param {string} dst */
  const save = dst =>
    `if [ "${dst}" = ${name} ] && [ -e ${quote(swapped)} ] && [ ! -e ${quote(saved)} ]; then : > ${quote(saved)}; printf 'Consumer save\\n' > "${dst}"; fi`
  intercept('mv', `${swap}\n${save('$2')}`)
  intercept('ln', `case "$1" in -s) d=$3;; *) d=$2;; esac\n${save('$d')}`)
  const output = both()
  assert.ok(fs.existsSync(saved), 'the save landed')
  assert.ok(!fs.lstatSync(file).isSymbolicLink(), 'the save is not replaced by the refused link')
  assert.equal(fs.readFileSync(file, 'utf8'), 'Consumer save\n')
  const [stash] = stashes('commands')
  assert.ok(stash, output)
  assert.equal(fs.readlinkSync(path.join(at.project, '.opencode/commands', stash, 'craft-review.md')), foreign)
  assert.ok(output.includes(`! ${name} saved during installation is in ./commands/${stash}`), output)
  assert.match(output, /Done\./)
})

/** A pre-move craft checkout at `root`: its installer under opencode/ and its skills beside. @param {string} root */
const preMoveCheckout = root => {
  put(path.join(root, 'opencode', 'install.sh'))
  put(path.join(root, 'skills', 'tdd', 'SKILL.md'))
  return root
}

test("links of an install from before the move to integrations/ are craft's, of this checkout and of the previous one (issue 602)", () => {
  const previous = preMoveCheckout(path.join(at.dir, 'previous'))
  preLink('plugins/craft-rust', path.join(previous, 'opencode', 'plugin'))
  preLink('skills/tdd', path.join(previous, 'skills', 'tdd'))
  preLink('commands/craft-review.md', path.join(at.repo, 'opencode', 'commands', 'craft-review.md'))
  const output = both()
  assert.deepEqual(
    [linkOf('skills/tdd'), linkOf('commands/craft-review.md')],
    [path.join(at.repo, 'skills', 'tdd'), path.join(at.oc, 'commands', 'craft-review.md')],
  )
  assert.doesNotMatch(output, /keeping custom link/)
  assert.equal(linkOf('plugins/craft-rust'), null, 'the pre-move plugin directory link is removed, so 2.x loads one plugin')
  assert.ok(output.includes('- ./plugins/craft-rust (stale)'), output)
})

test('a plugin directory link into the config itself does not make the config a previous checkout (issue 602)', () => {
  const config = path.join(at.dir, 'config', 'opencode')
  const mine = path.join(config, 'mine', 'tool.ts')
  put(mine)
  fs.mkdirSync(path.join(config, 'plugins'), { recursive: true })
  fs.symlinkSync(path.join(config, 'plugin'), path.join(config, 'plugins', 'craft-rust'))
  fs.symlinkSync(mine, path.join(config, 'plugins', 'tool.ts'))
  install(undefined, '--global')
  assert.equal(fs.readlinkSync(path.join(config, 'plugins', 'tool.ts')), mine)
  assert.equal(fs.readlinkSync(path.join(config, 'plugins', 'craft-rust')), path.join(config, 'plugin'))
})

test('a directory saved while a refused link is given back keeps nothing of craft inside it, and the link is kept and named (issue 602)', () => {
  const file = repointable()
  const foreign = path.join(at.dir, 'foreign.md')
  put(foreign, 'foreign\n')
  const swapped = path.join(at.dir, 'swapped')
  const realLn = execFileSync('sh', ['-c', 'command -v ln'], { encoding: 'utf8' }).trim()
  const name = './commands/craft-review.md'
  intercept(
    'mv',
    `if [ "$1" = ${name} ] && [ ! -e ${quote(swapped)} ]; then : > ${quote(swapped)}; unlink "$1"; ${quote(realLn)} -s ${quote(foreign)} "$1"; fi`,
  )
  intercept('ln', `if [ "$1" = -s ] && [ "$3" = ${name} ] && [ -e ${quote(swapped)} ] && [ ! -e "$3" ]; then mkdir "$3"; fi`)
  const output = both()
  assert.deepEqual(fs.readdirSync(file), [])
  const [stash] = stashes('commands')
  assert.ok(stash, output)
  assert.equal(fs.readlinkSync(path.join(at.project, '.opencode/commands', stash, 'craft-review.md')), foreign)
  assert.ok(output.includes(`! ${name} saved during installation is in ./commands/${stash}`), output)
})

test("a pre-move install's dropped agent link is kept and named for its owner, like any earlier checkout's (issue 602)", () => {
  put(path.join(at.oc, 'agents/rust-reviewer.md'), source)
  const previous = path.join(preMoveCheckout(path.join(at.dir, 'previous')), 'opencode')
  preLink('plugins/craft-rust', path.join(previous, 'plugin'))
  preLink('agents/rust-older.md', path.join(previous, 'agents/rust-older.md'))
  keeps(() => install(), ['agents/rust-older.md'])
  assert.equal(linkOf('agents/rust-older.md'), path.join(previous, 'agents/rust-older.md'))
})

test('a plugin link naming some opencode/plugin directory is trusted only when it names a craft checkout (issue 602)', () => {
  const dotfiles = path.join(at.dir, 'dotfiles')
  fs.mkdirSync(path.join(dotfiles, 'opencode', 'plugin'), { recursive: true })
  put(path.join(dotfiles, 'skills', 'mine', 'SKILL.md'))
  put(path.join(dotfiles, 'opencode', 'notes.md'))
  preLink('plugins/craft-rust', path.join(dotfiles, 'opencode', 'plugin'))
  preLink('skills/mine', path.join(dotfiles, 'skills', 'mine'))
  preLink('commands/notes.md', path.join(dotfiles, 'opencode', 'notes.md'))
  put(path.join(dotfiles, 'opencode', 'commands', 'craft-review.md'))
  preLink('commands/craft-review.md', path.join(dotfiles, 'opencode', 'commands', 'craft-review.md'))
  put(path.join(dotfiles, 'opencode', 'agents', 'mine.md'))
  preLink('agents/mine.md', path.join(dotfiles, 'opencode', 'agents', 'mine.md'))
  const output = both()
  assert.equal(linkOf('skills/mine'), path.join(dotfiles, 'skills', 'mine'))
  assert.equal(linkOf('commands/notes.md'), path.join(dotfiles, 'opencode', 'notes.md'))
  assert.equal(linkOf('commands/craft-review.md'), path.join(dotfiles, 'opencode', 'commands', 'craft-review.md'), 'not repointed')
  assert.equal(linkOf('agents/mine.md'), path.join(dotfiles, 'opencode', 'agents', 'mine.md'))
  assert.equal(linkOf('plugins/craft-rust'), path.join(dotfiles, 'opencode', 'plugin'), "not a craft checkout: its link stays the user's")
  assert.doesNotMatch(output, /\(stale\)|no longer ships/)
})

test("this checkout's own pre-move agent link is craft's: a dropped agent is kept and named (issue 602)", () => {
  put(path.join(at.oc, 'agents/rust-reviewer.md'), source)
  // No plugin link names this checkout: its pre-move layout is craft's by itself.
  preLink('agents/rust-older.md', path.join(at.repo, 'opencode', 'agents', 'rust-older.md'))
  keeps(() => install(), ['agents/rust-older.md'])
  assert.equal(linkOf('agents/rust-older.md'), path.join(at.repo, 'opencode', 'agents', 'rust-older.md'))
})

test('a previous checkout pulled past the move is still a craft checkout: its skill links are repointed (issue 602)', () => {
  const previous = path.join(at.dir, 'previous')
  put(path.join(previous, 'integrations', 'opencode', 'install.sh'))
  put(path.join(previous, 'skills', 'tdd', 'SKILL.md'))
  preLink('plugins/craft-rust', path.join(previous, 'opencode', 'plugin'))
  preLink('skills/tdd', path.join(previous, 'skills', 'tdd'))
  const output = both()
  assert.equal(linkOf('skills/tdd'), path.join(at.repo, 'skills', 'tdd'))
  assert.equal(linkOf('plugins/craft-rust'), null, output)
})
