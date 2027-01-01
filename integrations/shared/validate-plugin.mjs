// The Claude Code plugin manifest validated as it installs. The delivery at integrations/claude-code reaches the
// shared skills/, integrations/shared/, content/, integrations/claude-code/src/ and README.md through symlinks, and the validator reads nothing inside a symlinked
// directory (it warns, and --strict fails on the warning) — while an install copies the delivery with each link
// dereferenced into a real directory (realm @nick/craft, #460). So the delivery is materialized the same way
// (`cargo xtask materialize-claude-code --lay`, which also builds the release's symlink-free branch;
// integrations/shared/laid-out.mjs) into a temporary directory, and that copy is what `claude plugin validate <copy>/.claude-plugin/plugin.json --strict`
// reads (the plugin manifest path also reads hooks/hooks.json). The two plugins the delivery splits into, which no
// release publishes yet, are laid and validated the same way (`--plugin review|developer`, #924). The plugin left behind
// under the name `craft` is real files alone and is validated where it lies (#1112). The marketplace manifest stays the
// gate's own `plugin validate . --strict` row.
//
// Run: node integrations/shared/validate-plugin.mjs   (the validator through `npx --yes @anthropic-ai/claude-code`)
import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { DELIVERY, layOut } from './laid-out.mjs'
import { ROOT } from './repo-root.mjs'
import { outputLines, runIfMain } from './script-main.mjs'

/** @typedef {(cmd: string, args: string[]) => number | null} Exec @typedef {(into: string, plugin?: 'review' | 'developer') => string} Lay */

/** The left-behind `craft`, which an install copies as it lies. */
const MOVED = path.join('integrations', 'moved', 'claude-code')

/**
 * The trees validated, each found as its turn comes: the whole delivery, each plugin it splits into, the left-behind one.
 * @param {(plugin?: 'review' | 'developer') => string} lay @returns {{ what: string, root: () => string }[]}
 */
const trees = lay => [
  { what: `the materialized ${DELIVERY}`, root: () => lay() },
  { what: `the materialized ${DELIVERY} (--plugin review)`, root: () => lay('review') },
  { what: `the materialized ${DELIVERY} (--plugin developer)`, root: () => lay('developer') },
  { what: MOVED, root: () => path.join(ROOT, MOVED) },
]

/** @type {Exec} */
function spawnValidator(cmd, args) {
  return spawnSync(cmd, args, { stdio: 'inherit' }).status
}

/**
 * @param {string[]} _argv @param {NodeJS.ProcessEnv} _env  unused: the validator inherits the process environment
 * @param {{ exec?: Exec, lay?: Lay }} [deps]  injected by tests
 * @returns {import('./script-main.mjs').ScriptResult}
 */
export function run(_argv, _env, { exec = spawnValidator, lay = (into, plugin) => layOut('claude-code', into, plugin) } = {}) {
  const o = outputLines()
  let exitCode = 0
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-plugin-'))
  try {
    for (const { what, root } of trees(plugin => lay(tmp, plugin))) {
      const manifest = path.join(root(), '.claude-plugin', 'plugin.json')
      o.stdout.push(`validate-plugin: ${what} at ${path.dirname(path.dirname(manifest))}`)
      const status = exec('npx', ['--yes', '@anthropic-ai/claude-code', 'plugin', 'validate', manifest, '--strict'])
      if (status === 0) continue
      o.stderr.push(`validate-plugin: the validator failed on ${what} (exit ${status ?? 'signal'})`)
      exitCode = 1
    }
    return { exitCode, ...o }
  } catch (e) {
    o.stderr.push(`validate-plugin: ${e instanceof Error ? e.message : String(e)}`)
    return { exitCode: 1, ...o }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true })
  }
}

await runIfMain(import.meta.url, run)
