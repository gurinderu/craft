// What the TypeScript compiler says of the shipped workflow scripts (integrations/claude-code/workflows/, generated from
// integrations/claude-code/src/ by integrations/shared/build-engines.mjs): every name a built engine uses resolves in the
// Workflow sandbox, and every integrations/shared/ module an engine bundles is read by the strict type check. A wrapper of
// tsc, so it stays a script; the repository's own checks of the same scripts — their syntax in the sandbox's wrapper,
// their CRAFT_VERSION stamps and launch names — are `cargo xtask check-workflows` (cli/xtask/src/workflows.rs).
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { typedScopeProblems } from './typed-scope.mjs'
import { builtNameProblems } from './built-sandbox-names.mjs'
import { libModulesOf } from './engine-form.mjs'
import { loadTypescript, runTsc, tscMissingMessage } from './run-tsc.mjs'
import { outputLines, runIfMain } from './script-main.mjs'
import { parseJson } from './json-object.mjs'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')

/** @typedef {{ stdout: string[], stderr: string[] }} Lines */

/** Every integrations/shared/ module the engines in integrations/claude-code/src/ carry, each listed once. @param {string} root @param {string[]} srcFiles @returns {string[]} */
const bundledSources = (root, srcFiles) => [...new Set(srcFiles.flatMap(f => libModulesOf(root, `integrations/claude-code/src/${f}`)))]

// What ships is held whole to the sandbox's names: a bundled engine carries the integrations/shared/ code it imports, typed
// against Node in integrations/shared/ and run where the sandbox has far less (integrations/shared/built-sandbox-names.mjs).
/** @param {string} root @param {Lines} o @returns {number} failures */
function builtNames(root, o) {
  const ts = loadTypescript(root)
  const { problems, files } = ts ? builtNameProblems(root, ts) : { problems: [tscMissingMessage(root)], files: 0 }
  for (const p of problems) o.stderr.push(`FAIL  ${p}`)
  if (!problems.length) o.stdout.push(`ok    every name in the ${files} built engine(s) resolves in the sandbox`)
  return problems.length
}

// Every integrations/shared/ module an engine carries must be read by the strict type check, at full strictness, with nothing
// switched off — asked of tsc itself, which needs `npm ci --prefix integrations/opencode/plugin` (CI runs it before this).
/** @param {string} root @param {string[]} sources @returns {string[]} */
function scopeProblemsOf(root, sources) {
  const ts = loadTypescript(root)
  const listed = runTsc(root, ['-p', path.join(root, 'integrations/shared', 'tsconfig.json'), '--listFilesOnly'])
  const shown = runTsc(root, ['-p', path.join(root, 'integrations/shared', 'tsconfig.json'), '--showConfig'])
  if (listed.missing || shown.missing || !ts) return [tscMissingMessage(root)]
  if (listed.status || shown.status) {
    const bad = listed.status ? listed : shown
    return [`tsc -p integrations/shared/tsconfig.json failed: ${`${bad.stdout}\n${bad.stderr}`.trim().split('\n').slice(0, 5).join(' | ')}`]
  }
  return typedScopeProblems({
    root,
    sources,
    typedFiles: listed.stdout.split('\n').filter(Boolean),
    config: parseJson(shown.stdout),
    readSource: s => fs.readFileSync(path.join(root, s), 'utf8'),
    ts,
  })
}

/** @param {string} dir @returns {string[]} its `.js` files, none when it is absent */
const enginesIn = dir =>
  fs.existsSync(dir)
    ? fs
        .readdirSync(dir)
        .filter(f => f.endsWith('.js'))
        .sort()
    : []

/**
 * tsc's two checks of what ships; takes no arguments.
 * @param {string[]} _argv @param {NodeJS.ProcessEnv} _env  unused: it reads no environment
 * @param {string} [root]  the checkout to check
 * @returns {import('./script-main.mjs').ScriptResult}
 */
export function run(_argv, _env, root = ROOT) {
  /** @type {Lines} */
  const o = outputLines()
  const failed = builtNames(root, o)
  const scopeProblems = scopeProblemsOf(root, bundledSources(root, enginesIn(path.join(root, 'integrations/claude-code/src'))))
  for (const p of scopeProblems) o.stderr.push(`FAIL  ${p}`)
  if (!scopeProblems.length) o.stdout.push('ok    every bundled integrations/shared/ module is read by the strict type check, nothing switched off')
  return { exitCode: failed || scopeProblems.length ? 1 : 0, ...o }
}

await runIfMain(import.meta.url, run)
