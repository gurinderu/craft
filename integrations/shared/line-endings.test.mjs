// A clone of this repository holds LF whatever its user's core.autocrlf: with CRLF `sh` fails on the hooks and on
// bin/craft, and the hooks end in `|| true`, so nobody is told (realm @nick/craft, node #1124). The branches a release
// writes for Claude Code and OpenCode are trees of their own, with no such rule yet: nothing here speaks for them.
// `git ls-files --eol` prints, per tracked file, the line endings in the index and the attributes git resolves; a
// symlink, an empty and a binary file have none to hold.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { ROOT } from './repo-root.mjs'

// The user's and the system's attributes are left out: a clone gets what the repository says. This checkout's own
// .git/info/attributes still counts; git has no switch for it, and a fresh clone has none.
const GIT = ['-c', 'core.attributesFile=/dev/null', 'ls-files', '--eol', '-z']

test('every tracked text file is checked out with LF, the scripts without an extension included', () => {
  const env = { ...process.env, GIT_ATTR_NOSYSTEM: '1' }
  const listed = execFileSync('git', GIT, { cwd: ROOT, encoding: 'utf8', env }).split('\0')
  const text = listed.filter(line => /^i\/(?:lf|crlf|mixed) /.test(line))
  for (const script of ['bin/craft', '.githooks/pre-commit', 'integrations/shared/craft-hook.sh'])
    assert.ok(
      text.some(line => line.endsWith(`\t${script}`)),
      `git lists no ${script} among the text files`,
    )
  const loose = text.filter(line => !/^i\/lf .* eol=lf\s*\t/.test(line))
  assert.deepEqual(loose, [], 'a clone with core.autocrlf=true gives these CRLF: .gitattributes must hold them to eol=lf')
})
