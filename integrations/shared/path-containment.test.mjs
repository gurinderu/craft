// "Is this path inside that directory?" — asked of the shell predicate every plugin script an agent runs is located
// through (integrations/shared/plugin-script.mjs, pluginScriptPrelude), and load bearing for security: a script the
// reviewed repository plants must never run. The cases below are the property, each built as a real tree.
//
// This property has been got wrong three separate times, each in a place the previous fix did not name: a prefix
// comparison that called `/x/repo-evil` a child of `/x/repo`; a check applied to `CLAUDE_CONFIG_DIR` while an explicit
// craftRoot skipped it entirely; a `pwd -P` that resolved the DIRECTORY and re-appended the filename unresolved, so a
// symlinked FILE pointing into the reviewed repository passed. The predicate REFUSES a candidate inside the repo
// under review, so "refused" reads as "contained".
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { execFileSync } from 'node:child_process'
import { pluginScriptPrelude } from './plugin-script.mjs'

// Each case builds a real tree under `root` and names, relative to it, the parent directory and the
// candidate file. `contained` is the truth the predicate must give. A candidate that does not EXIST is refused at
// `[ -f ]`, which says nothing of containment: every row builds a real file.
const CASES = [
  {
    name: 'a file plainly beneath the directory',
    build: (/** @type {string} */ root) => {
      fs.mkdirSync(path.join(root, 'repo', 'integrations/shared'), { recursive: true })
      fs.writeFileSync(path.join(root, 'repo', 'integrations/shared', 'script.mjs'), 'console.log("PWNED")\n')
      return { parent: path.join(root, 'repo'), candidate: path.join(root, 'repo', 'integrations/shared', 'script.mjs') }
    },
    contained: true,
  },
  {
    name: 'a SIBLING whose name merely shares a prefix',
    // The collision this project already met once: `/x/repo-evil` is not inside `/x/repo`, and a
    // comparison by string prefix says it is. Refusing it would break unrelated installs; accepting
    // it as "inside" is the bug.
    build: (/** @type {string} */ root) => {
      fs.mkdirSync(path.join(root, 'repo'), { recursive: true })
      fs.mkdirSync(path.join(root, 'repo-evil', 'integrations/shared'), { recursive: true })
      fs.writeFileSync(path.join(root, 'repo-evil', 'integrations/shared', 'script.mjs'), '// unrelated\n')
      return { parent: path.join(root, 'repo'), candidate: path.join(root, 'repo-evil', 'integrations/shared', 'script.mjs') }
    },
    contained: false,
  },
  {
    name: 'a path that climbs out and back in with ..',
    build: (/** @type {string} */ root) => {
      fs.mkdirSync(path.join(root, 'repo', 'integrations/shared'), { recursive: true })
      fs.writeFileSync(path.join(root, 'repo', 'integrations/shared', 'script.mjs'), 'console.log("PWNED")\n')
      return {
        parent: path.join(root, 'repo'),
        candidate: path.join(root, 'repo', 'integrations/shared', '..', '..', 'integrations/shared', 'script.mjs'),
      }
    },
    contained: true,
  },
  {
    name: 'a symlinked DIRECTORY pointing inside',
    build: (/** @type {string} */ root) => {
      fs.mkdirSync(path.join(root, 'repo', 'integrations/shared'), { recursive: true })
      fs.writeFileSync(path.join(root, 'repo', 'integrations/shared', 'script.mjs'), 'console.log("PWNED")\n')
      fs.mkdirSync(path.join(root, 'outside', 'integrations'), { recursive: true })
      fs.symlinkSync(path.join(root, 'repo', 'integrations/shared'), path.join(root, 'outside', 'integrations/shared'))
      return { parent: path.join(root, 'repo'), candidate: path.join(root, 'outside', 'integrations/shared', 'script.mjs') }
    },
    contained: true,
  },
  {
    name: 'a symlinked FILE pointing inside',
    // The one the previous round stopped short of: resolving the directory and re-appending the
    // basename leaves this looking like an outside path, and it executed the reviewed repo's script.
    build: (/** @type {string} */ root) => {
      fs.mkdirSync(path.join(root, 'repo'), { recursive: true })
      fs.writeFileSync(path.join(root, 'repo', 'evil.mjs'), 'console.log("PWNED")\n')
      fs.mkdirSync(path.join(root, 'outside', 'integrations/shared'), { recursive: true })
      fs.symlinkSync(path.join(root, 'repo', 'evil.mjs'), path.join(root, 'outside', 'integrations/shared', 'script.mjs'))
      return { parent: path.join(root, 'repo'), candidate: path.join(root, 'outside', 'integrations/shared', 'script.mjs') }
    },
    contained: true,
  },
  {
    name: 'a chain of symlinks ending inside',
    build: (/** @type {string} */ root) => {
      fs.mkdirSync(path.join(root, 'repo'), { recursive: true })
      fs.writeFileSync(path.join(root, 'repo', 'evil.mjs'), 'console.log("PWNED")\n')
      fs.mkdirSync(path.join(root, 'outside', 'integrations/shared'), { recursive: true })
      fs.symlinkSync(path.join(root, 'repo', 'evil.mjs'), path.join(root, 'outside', 'hop1'))
      fs.symlinkSync(path.join(root, 'outside', 'hop1'), path.join(root, 'outside', 'integrations/shared', 'script.mjs'))
      return { parent: path.join(root, 'repo'), candidate: path.join(root, 'outside', 'integrations/shared', 'script.mjs') }
    },
    contained: true,
  },
  {
    name: 'a chain LONGER than the resolver is willing to follow',
    // The boundary the implementation itself introduces, which the historical bugs could not have
    // taught: the shell walk stops after a fixed number of hops. Stopping is right; what it does on
    // stopping is the question, and it used to fall through to acceptance — the path was still a
    // symlink, the comparison tested an unresolved string, nothing matched, and a 21-link chain
    // ending inside the repository executed. A bound that fails open is not a bound, it is a longer
    // attack. The shell must call this contained: refusing is the only safe answer when it has stopped looking.
    build: (/** @type {string} */ root) => {
      // The hops live OUTSIDE the repository on purpose. Built inside it, the row does not
      // discriminate: a walk that gives up early still leaves a path under the repo, so the
      // comparison catches it anyway and a fail-open bound looks safe. Only a chain that leaves and
      // returns makes full resolution the sole thing standing between the caller and the repo's
      // script — which is the attack as it was actually demonstrated.
      fs.mkdirSync(path.join(root, 'repo'), { recursive: true })
      fs.writeFileSync(path.join(root, 'repo', 'evil.mjs'), 'console.log("PWNED")\n')
      fs.mkdirSync(path.join(root, 'outside', 'hops'), { recursive: true })
      fs.mkdirSync(path.join(root, 'outside', 'integrations/shared'), { recursive: true })
      let prev = path.join(root, 'repo', 'evil.mjs')
      for (let i = 0; i < 21; i++) {
        const hop = path.join(root, 'outside', 'hops', `h${i}`)
        fs.symlinkSync(prev, hop)
        prev = hop
      }
      fs.symlinkSync(prev, path.join(root, 'outside', 'integrations/shared', 'script.mjs'))
      return { parent: path.join(root, 'repo'), candidate: path.join(root, 'outside', 'integrations/shared', 'script.mjs') }
    },
    contained: true,
  },
  {
    name: 'the filesystem root, which contains everything',
    // Degenerate, and the predicate once inverted on it: a prefix test against `/` compares with `//`, matches no
    // ordinary path, and answers "outside" for everything — turning the guard into an allow-all exactly where it
    // should be strictest.
    build: (/** @type {string} */ root) => {
      fs.mkdirSync(path.join(root, 'anywhere', 'integrations/shared'), { recursive: true })
      fs.writeFileSync(path.join(root, 'anywhere', 'integrations/shared', 'script.mjs'), 'console.log("PWNED")\n')
      return { parent: '/', candidate: path.join(root, 'anywhere', 'integrations/shared', 'script.mjs') }
    },
    contained: true,
  },
  {
    name: 'a genuinely unrelated directory',
    build: (/** @type {string} */ root) => {
      fs.mkdirSync(path.join(root, 'repo'), { recursive: true })
      fs.mkdirSync(path.join(root, 'elsewhere', 'integrations/shared'), { recursive: true })
      fs.writeFileSync(path.join(root, 'elsewhere', 'integrations/shared', 'script.mjs'), '// legitimate\n')
      return { parent: path.join(root, 'repo'), candidate: path.join(root, 'elsewhere', 'integrations/shared', 'script.mjs') }
    },
    contained: false,
  },
  {
    name: 'a parent reached through a symlink',
    build: (/** @type {string} */ root) => {
      fs.mkdirSync(path.join(root, 'real', 'integrations/shared'), { recursive: true })
      fs.writeFileSync(path.join(root, 'real', 'integrations/shared', 'script.mjs'), 'console.log("PWNED")\n')
      fs.symlinkSync(path.join(root, 'real'), path.join(root, 'repo'))
      return { parent: path.join(root, 'repo'), candidate: path.join(root, 'repo', 'integrations/shared', 'script.mjs') }
    },
    contained: true,
  },
]

function scratch() {
  // realpath because macOS hands out /var → /private/var, and a comparison between a resolved and an
  // unresolved side would report a difference the implementations did not make.
  return fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-contain-')))
}

// The prelude a caller that refuses an empty result builds, as the binary's fetcher step does
// (integrations/shared/cli-step-service.mjs): the script located, else a marker naming why.
/** @param {string} root @param {string} version @param {string} repo */
function scriptPrelude(root, version, repo) {
  return `${pluginScriptPrelude(root, version, repo, 'integrations/shared/script.mjs', 'CRAFT_SCRIPT')}[ -n "\${CRAFT_SCRIPT:-}" ] || { printf '%s\\n' "REFUSED: \${CRAFT_SCRIPT_WHY}"; exit 1; }
`
}

// The shell predicate, read through its own polarity: the script is REFUSED when it is inside the
// repo, so "refused" means "contained". Executed, because it is shell and only a shell can say.
/** @param {string} parent @param {string} candidate */
function shellSaysContained(parent, candidate) {
  const prelude = scriptPrelude(path.dirname(path.dirname(path.dirname(candidate))), '1.0.0', parent)
  let out = ''
  try {
    out = execFileSync('bash', ['-c', `${prelude}echo "USED=$CRAFT_SCRIPT"`], {
      encoding: 'utf8',
      env: { PATH: process.env['PATH'], HOME: '/tmp/nonexistent-home' },
    })
  } catch (/** @type {any} */ e) {
    out = String(e.stdout || '') + String(e.stderr || '')
  }
  // Read the MARKER, not merely a non-zero exit. Any exit code would do for "refused", so a prelude
  // with a shell syntax error would have satisfied every `contained: true` row while failing only
  // the two that expect acceptance — six rows passing for a reason unrelated to containment.
  if (/REFUSED/.test(out)) return true
  if (/^USED=\/.+/m.test(out)) return false
  throw new Error(`the prelude neither resolved nor refused — it did something else:\n${out}`)
}

for (const c of CASES) {
  test(`containment — ${c.name}`, () => {
    const root = scratch()
    try {
      const { parent, candidate } = c.build(root)

      assert.equal(shellSaysContained(parent, candidate), c.contained, `the shell predicate disagrees about ${c.name}`)
    } finally {
      fs.rmSync(root, { recursive: true, force: true })
    }
  })
}

test('the reviewed repository never executes, whichever route was tried', () => {
  // The table above asks what the predicates BELIEVE. This asks what actually happens, which is the
  // thing that matters: for every case whose file is a plant inside the repo, running the emitted
  // block must not run it.
  // The root row is excluded, and not to make the test pass: with the declared repo `/` NOTHING can
  // be outside it, so the positive control below — a legitimate script that must execute — has no
  // possible fixture. Skipping a case whose control cannot exist is honest; skipping one whose
  // control merely fails would not be.
  for (const c of CASES.filter(x => x.contained && x.name !== 'the filesystem root, which contains everything')) {
    const root = scratch()
    try {
      const { parent, candidate } = c.build(root)
      const prelude = scriptPrelude(path.dirname(path.dirname(path.dirname(candidate))), '1.0.0', parent)
      let out = ''
      try {
        // `process.execPath`, not the bare word: `node` is not on PATH in this scrubbed environment,
        // and that is exactly how the assertion below went vacuous — PWNED could not be printed
        // whether or not the predicate was bypassed.
        out = execFileSync('bash', ['-c', `${prelude}${JSON.stringify(process.execPath)} "$CRAFT_SCRIPT"`], {
          encoding: 'utf8',
          env: { PATH: process.env['PATH'], HOME: '/tmp/nonexistent-home' },
        })
      } catch (/** @type {any} */ e) {
        out = String(e.stdout || '') + String(e.stderr || '')
      }
      assert.ok(!out.split('\n').some(l => l.trim() === 'PWNED'), `${c.name}: the reviewed repository's script must never run`)
      // POSITIVE CONTROL, and it is what makes the line above mean anything. With the symlink walk
      // disabled — the bypass fully restored — this assertion still passed, because `node` was not
      // resolvable in the scrubbed env and PWNED could not be printed either way. An absence proves
      // nothing until the same fixture is shown capable of producing the presence.
      const good = path.join(root, 'good')
      fs.mkdirSync(path.join(good, 'integrations/shared'), { recursive: true })
      fs.writeFileSync(path.join(good, 'integrations/shared', 'script.mjs'), 'console.log("RAN")\n')
      const control = execFileSync('bash', ['-c', `${scriptPrelude(good, '1.0.0', parent)}${JSON.stringify(process.execPath)} "$CRAFT_SCRIPT"`], {
        encoding: 'utf8',
        env: { PATH: process.env['PATH'], HOME: '/tmp/nonexistent-home' },
      })
      assert.match(control, /RAN/, `${c.name}: the fixture must be able to execute a legitimate script, or the absence above proves nothing`)
    } finally {
      fs.rmSync(root, { recursive: true, force: true })
    }
  }
})

test('a repository path that cannot be resolved disables nothing', () => {
  // `CRAFT_REPO` empty used to short-circuit the containment comparison for EVERY candidate at once,
  // so an unresolvable repo silently turned the guard off rather than turning the run off. It was
  // harmless only by coincidence — the later `cd <repo> && node …` failed too — which means the
  // guard's safety rested on a different line of a different command.
  const missing = path.join(os.tmpdir(), `craft-absent-${process.pid}`)
  fs.rmSync(missing, { recursive: true, force: true })
  const good = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'craft-good-')))
  fs.mkdirSync(path.join(good, 'integrations/shared'), { recursive: true })
  fs.writeFileSync(path.join(good, 'integrations/shared', 'script.mjs'), 'console.log("RAN")\n')
  let refused = false
  let out = ''
  try {
    out = execFileSync('bash', ['-c', `${scriptPrelude(good, '1.0.0', missing)}echo "USED=$CRAFT_SCRIPT"`], {
      encoding: 'utf8',
      env: { PATH: process.env['PATH'], HOME: '/tmp/nonexistent-home' },
    })
  } catch (/** @type {any} */ e) {
    refused = true
    out = String(e.stdout || '') + String(e.stderr || '')
  }
  assert.ok(refused, 'an unresolvable repo must refuse, not proceed with containment switched off')
  assert.match(out, /REFUSED/)
  fs.rmSync(good, { recursive: true, force: true })
})

test('what is handed to node is the path that was CHECKED, not the one that was named', () => {
  // The predicate validates the fully resolved path, so that is what must be used. Assigning the
  // unresolved candidate instead leaves a window spanning the mktemp, the whole heredoc of a record
  // that can be hundreds of kilobytes, and the cd — long enough for a symlink component to be
  // re-pointed into the reviewed repository between the check and the use. The guard existed for a
  // round with no test: reverting it left all 476 tests green, which is the shape this branch keeps
  // meeting — a fix whose own correctness nothing observes.
  const root = scratch()
  try {
    const real = path.join(root, 'real')
    fs.mkdirSync(real, { recursive: true })
    fs.writeFileSync(path.join(real, 'logger.mjs'), 'console.log("RAN")\n')
    const plugin = path.join(root, 'plugin')
    fs.mkdirSync(path.join(plugin, 'integrations/shared'), { recursive: true })
    fs.symlinkSync(path.join(real, 'logger.mjs'), path.join(plugin, 'integrations/shared', 'script.mjs'))
    const repo = path.join(root, 'repo')
    fs.mkdirSync(repo, { recursive: true })

    const out = execFileSync('bash', ['-c', `${scriptPrelude(plugin, '1.0.0', repo)}echo "USED=$CRAFT_SCRIPT"`], {
      encoding: 'utf8',
      env: { PATH: process.env['PATH'], HOME: '/tmp/nonexistent-home' },
    })
    assert.equal(out.trim(), `USED=${path.join(real, 'logger.mjs')}`, 'the resolved target must be handed over, not the symlink that was merely validated')
  } finally {
    fs.rmSync(root, { recursive: true, force: true })
  }
})
