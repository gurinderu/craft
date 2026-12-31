// A delivery laid out as its release lays it out, by the release's own tool (realm @nick/craft, node #562 B12):
// `cargo xtask materialize-claude-code --lay <dir>` (every symlink of integrations/claude-code dereferenced) or
// `cargo xtask materialize-opencode --lay <dir>` (the OpenCode 2.x package), run in the checkout's cli/. The first takes
// `--plugin review|developer` too: the tree of one of the two plugins it splits into, which no release publishes yet
// (#924). What reads a delivery as a consumer gets it — the plugin validator, the tests that run the packages — reads
// it from here.
import { spawnSync } from 'node:child_process'
import path from 'node:path'
import { ROOT } from './repo-root.mjs'

/** The Claude Code delivery inside a checkout. */
export const DELIVERY = path.join('integrations', 'claude-code')

/**
 * The `kind` delivery of this checkout laid out under `into`; its root. The tool lays out the checkout it was built
 * in, so there is no other root to name. Throws with cargo's own words when it fails.
 * @param {'claude-code' | 'opencode'} kind @param {string} into  an empty directory
 * @param {'review' | 'developer'} [plugin]  of `claude-code` alone: that plugin's tree in place of the whole delivery
 * @returns {string}
 */
export function layOut(kind, into, plugin) {
  const r = spawnSync('cargo', ['xtask', `materialize-${kind}`, '--lay', into, ...(plugin ? ['--plugin', plugin] : [])], {
    cwd: path.join(ROOT, 'cli'),
    encoding: 'utf8',
  })
  if (r.status !== 0) throw new Error(`cargo xtask materialize-${kind} --lay: ${(r.stderr || String(r.error ?? `exit ${String(r.status)}`)).trim()}`)
  return r.stdout.trim()
}
