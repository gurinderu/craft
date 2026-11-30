// tsc's checks of the shipped workflow scripts over a whole small checkout with tsc installed: a clean tree passes
// with both ok lines, and each check's failure alone fails it — also beside the other's, so no count cancels another.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { run } from './check-workflows-tsc.mjs'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')
const TSCONFIG = JSON.parse(fs.readFileSync(path.join(ROOT, 'integrations/shared', 'tsconfig.json'), 'utf8'))

const A_JS = "export const meta = { name: 'a' }\nreturn workflow('craft:a')\n"
/** @type {Record<string, string>} */
const CLEAN = {
  'integrations/shared/tsconfig.json': JSON.stringify({ ...TSCONFIG, include: ['**/*.mjs'] }),
  'integrations/shared/workflow-sandbox.d.ts': fs.readFileSync(path.join(ROOT, 'integrations/shared', 'workflow-sandbox.d.ts'), 'utf8'),
  'integrations/shared/one.mjs': 'export function one() { return 1 }\n',
  'integrations/claude-code/src/w.js':
    "import { one } from '../../shared/one.mjs'\n\nexport const meta = { name: 'w' }\n\nexport async function __run() {\nreturn one()\n}\n",
  'integrations/claude-code/workflows/b.js': "export const meta = { name: 'b' }\nreturn workflow('craft:b')\n",
  'integrations/claude-code/workflows/README.md': 'not an engine\n',
  'integrations/claude-code/workflows/a.js': A_JS,
}

const OK = {
  built: 'ok    every name in the 2 built engine(s) resolves in the sandbox',
  scope: 'ok    every bundled integrations/shared/ module is read by the strict type check, nothing switched off',
}
const TSC_MISSING =
  'FAIL  tsc is not installed at integrations/opencode/plugin/node_modules/typescript/bin/tsc — run npm ci --prefix integrations/opencode/plugin'

/** @param {Record<string, string | null>} changes  null drops a file @param {{ tsc?: boolean }} [opts] */
async function gate(changes, { tsc = true } = {}) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'craft-cwg-'))
  try {
    for (const [rel, body] of Object.entries({ ...CLEAN, ...changes })) {
      if (body === null) continue
      fs.mkdirSync(path.dirname(path.join(root, rel)), { recursive: true })
      fs.writeFileSync(path.join(root, rel), body)
    }
    fs.symlinkSync(path.join(ROOT, 'node_modules'), path.join(root, 'node_modules'))
    if (tsc) {
      fs.mkdirSync(path.join(root, 'integrations', 'opencode', 'plugin'), { recursive: true })
      fs.symlinkSync(
        path.join(ROOT, 'integrations', 'opencode', 'plugin', 'node_modules'),
        path.join(root, 'integrations', 'opencode', 'plugin', 'node_modules'),
      )
    }
    return run([], {}, root)
  } finally {
    fs.rmSync(root, { recursive: true, force: true })
  }
}

const UNTYPED = {
  'integrations/shared/tsconfig.json': JSON.stringify({ ...TSCONFIG, include: ['other.mjs'] }),
  'integrations/shared/other.mjs': 'export {}\n',
}
const UNTYPED_FAIL =
  'FAIL  integrations/shared/one.mjs is bundled into integrations/claude-code/workflows/ but not read by the strict type check (tsc -p integrations/shared/tsconfig.json)'
const NOWHERE = { 'integrations/claude-code/workflows/b.js': "export const meta = { name: 'b' }\nreturn workflow('craft:b', nowhere)\n" }
const NOWHERE_FAIL = "FAIL  integrations/claude-code/workflows/b.js:2:28 :: uses a name the Workflow sandbox does not provide — Cannot find name 'nowhere'."

test('a clean checkout passes, each check printing its ok line in order', async () => {
  const r = await gate({})
  assert.deepEqual(r.stderr, [])
  assert.deepEqual(r.stdout, [OK.built, OK.scope])
  assert.equal(r.exitCode, 0)
})

// Stryker rewrites integrations/shared/ in place while it runs: the real tree's checks then read mutated integrations/shared/ code.
test.skipIf(process.env['STRYKER_MUTATOR_WORKER'] !== undefined)('the real checkout passes', () => {
  const r = run([], process.env)
  assert.deepEqual(r.stderr, [])
  assert.equal(r.exitCode, 0)
})

test('an empty workflows/ fails the built-name check, which read nothing', async () => {
  const r = await gate({ 'integrations/claude-code/workflows/a.js': null, 'integrations/claude-code/workflows/b.js': null })
  assert.equal(r.exitCode, 1)
  assert.equal(r.stderr[0], 'FAIL  integrations/claude-code/workflows/ :: no .js engines found — the built-name check read nothing, so it cannot pass')
})

test('a name the sandbox lacks fails the gate, alone and beside an untyped bundled module', async () => {
  const alone = await gate(NOWHERE)
  assert.deepEqual(alone.stderr, [NOWHERE_FAIL])
  assert.deepEqual(alone.stdout, [OK.scope])
  assert.equal(alone.exitCode, 1)
  const both = await gate({ ...NOWHERE, ...UNTYPED })
  assert.deepEqual(both.stderr, [NOWHERE_FAIL, UNTYPED_FAIL])
  assert.equal(both.exitCode, 1)
})

// The scope check sits outside the failure count and fails the gate on its own.
test('a bundled integrations/shared/ module outside the strict type check fails the gate by itself', async () => {
  const r = await gate(UNTYPED)
  assert.deepEqual(r.stderr, [UNTYPED_FAIL])
  assert.deepEqual(r.stdout, [OK.built])
  assert.equal(r.exitCode, 1)
})

test('without tsc installed each tsc-backed check fails with the install hint', async () => {
  const r = await gate({}, { tsc: false })
  assert.deepEqual(r.stderr, [TSC_MISSING, TSC_MISSING])
  assert.equal(r.exitCode, 1)
})

test('a tsc rejecting integrations/shared/tsconfig.json fails the scope check with the first five lines it said', async () => {
  const bogus = Object.fromEntries(['x1', 'x2', 'x3', 'x4', 'x5', 'x6'].map(k => [k, true]))
  const r = await gate({
    'integrations/shared/tsconfig.json': JSON.stringify(
      { ...TSCONFIG, include: ['**/*.mjs'], compilerOptions: { ...TSCONFIG.compilerOptions, ...bogus } },
      null,
      1,
    ),
  })
  const [head, ...lines] = (r.stderr.at(-1) ?? '').split(' | ')
  assert.match(
    head ?? '',
    /^FAIL {2}tsc -p integrations\/shared\/tsconfig\.json failed: \S*integrations\/shared\/tsconfig\.json\(\d+,\d+\): error TS5023: Unknown compiler option 'x1'\.$/,
  )
  assert.deepEqual(
    lines.map(l => /'(x\d)'\.$/.exec(l)?.[1]),
    ['x2', 'x3', 'x4', 'x5'],
  )
  assert.equal(r.exitCode, 1)
})

test('a one-line tsc failure is reported trimmed, with no empty tail', async () => {
  const r = await gate({ 'integrations/shared/tsconfig.json': JSON.stringify({ ...TSCONFIG, include: ['nothing/*.mjs'] }) })
  assert.match(
    r.stderr.at(-1) ?? '',
    /^FAIL {2}tsc -p integrations\/shared\/tsconfig\.json failed: error TS18003: No inputs were found in config file '[^']*'\. Specified 'include' paths were '\["nothing\/\*\.mjs"\]' and 'exclude' paths were '\[\]'\.$/,
  )
  assert.equal(r.exitCode, 1)
})

// --showConfig does not look for the listed files; --listFilesOnly does, and its failure alone is enough.
test('a listed file tsc cannot find fails the scope check', async () => {
  const r = await gate({ 'integrations/shared/tsconfig.json': JSON.stringify({ ...TSCONFIG, include: ['**/*.mjs'], files: ['gone.mjs'] }) })
  assert.match(
    r.stderr.at(-1) ?? '',
    /^FAIL {2}tsc -p integrations\/shared\/tsconfig\.json failed: error TS6053: File '\S*integrations\/shared\/gone\.mjs' not found\. \| {3}The file is in the program because:/,
  )
  assert.equal(r.exitCode, 1)
})
