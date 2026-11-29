// Launch names are checked by structure, and each real site is falsified on its own (realm @nick/craft, #83):
// the sites come from parsing the shipped engines and bodies, not from a list, and every one is broken
// alone and must turn red at its own line — one break per loop would let a site the check misses hide.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { loadTypescript } from './run-tsc.mjs'
import { launchKnown, engineLaunchSites, launchProblems, AGENT_KEYS } from './launch-names.mjs'

const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..')
const ts = loadTypescript(ROOT)
if (!ts) throw new Error('typescript is not installed — run npm ci --prefix integrations/opencode/plugin')
const KNOWN = launchKnown(ROOT)
/** @param {string} src */
const sites = src => engineLaunchSites(/** @type {NonNullable<typeof ts>} */ (ts), src, KNOWN)
/** @param {string} src */
const problems = src => sites(src).filter(s => s.problem !== null)

const engines = fs
  .readdirSync(path.join(ROOT, 'integrations', 'claude-code', 'workflows'))
  .filter(f => f.endsWith('.js'))
  .sort()
  .map(f => ({ f, src: fs.readFileSync(path.join(ROOT, 'integrations', 'claude-code', 'workflows', f), 'utf8') }))
/** @param {string} src @param {number} start @param {number} end @param {string} text */
const splice = (src, start, end, text) => src.slice(0, start) + text + src.slice(end)

// The break that a site's own mistake looks like: the prefix dropped, or (for a launcher, which takes the
// bare name and qualifies it itself) the prefix written twice. A fallback launch is broken through the
// qualified launch it falls back from: without one before it, the bare launch is the whole launch. A name
// bound to the agent's literal is broken at the use, by spelling the agent there without the prefix.
/** @param {string} src @param {import('./launch-names.mjs').Site} s @returns {string} */
function breakSite(src, s) {
  if (/^[A-Za-z_$][\w$]*$/.test(s.text)) return splice(src, s.start, s.end, "'engine-service'")
  if (s.kind === 'launcher') return splice(src, s.start, s.end, `'${KNOWN.plugin}:${s.text.slice(1, -1)}'`)
  if (s.text.includes(`${KNOWN.plugin}:`)) return splice(src, s.start, s.end, s.text.replace(`${KNOWN.plugin}:`, ''))
  const before = src.lastIndexOf(`\`${KNOWN.plugin}:\${`, s.start)
  assert.ok(before >= 0, `fallback ${s.text} at line ${s.line} has no qualified launch before it`)
  return splice(src, before + 1, before + 1 + KNOWN.plugin.length + 1, '')
}

test('the shipped engines launch only under the prefixed name, and every engine that launches is seen', () => {
  for (const { f, src } of engines) {
    assert.deepEqual(
      problems(src).map(s => s.problem),
      [],
      f,
    )
    if (/\bworkflow\(|\bagentType\b/.test(src.replace(/\/\/.*$/gm, ''))) assert.ok(sites(src).length > 0, `${f} launches but no site was found`)
  }
  const all = engines.flatMap(({ f, src }) => sites(src).map(s => `${f}:${s.kind}`))
  // No engine calls `workflow(…)` itself: every nested run goes through integrations/shared/nested-workflow.mjs, whose
  // launcher parameter is not named `workflow` (a binding shadowing a sandbox global is renamed by the
  // bundler, realm @nick/craft, #210), so its qualified-first launch is executed by
  // integrations/shared/nested-workflow.test.mjs and each engine's launch is read at its launcher site.
  for (const kind of ['launcher', 'agent'])
    assert.ok(
      all.some(x => x.endsWith(`:${kind}`)),
      `no ${kind} site in the tree`,
    )
})

test('each engine launch site, broken alone, is red at its own line', () => {
  let n = 0
  for (const { f, src } of engines) {
    for (const s of sites(src)) {
      const red = problems(breakSite(src, s))
      assert.ok(
        red.some(r => r.line === s.line),
        `${f}:${s.line} (${s.kind} ${s.text}) broken stays green`,
      )
      n++
    }
  }
  assert.ok(n >= 10, `only ${n} engine sites falsified`)
})

/** @param {string} body */
const wrap = body => `export const meta = { name: 'w' }\n${body}\n`

test('engine shapes: each way to launch by an unresolvable name is refused, each sound one passes', () => {
  /** @type {[string, boolean][]} */
  const cases = [
    ["return await workflow('review', {})", false],
    ["return await workflow('craft:review', {})", true],
    ["return await workflow('craft:nope', {})", false],
    ["return await workflow('other:review', {})", false],
    ['return await workflow(n, {})', false],
    ['return await workflow()', false],
    ['try { await workflow(`craft:${n}`) } catch { await workflow(n) }', true],
    ["try { await workflow('x') } catch { await workflow(n) }", false],
    ["await launch(workflow, 'review', {})", true],
    ["await launch(workflow, 'craft:review', {})", false],
    ['await launch(workflow, n, {})', false],
    ['await launch(workflow)', false],
    ["agent('p', { agentType: 'craft:rust-reviewer' })", true],
    ["agent('p', { agentType: 'rust-reviewer' })", false],
    ["agent('p', { agentType: 'craft:nobody' })", false],
    ["agent('p', { agentType: pick() })", false],
    ["agent('p', { agentType })", false],
    // The consumer's own agent is named by its repository, marked at the launch (realm @nick/craft, node #295).
    ["agent('p', { agentType: consumerAgentType(name) })", true],
    ["agent('p', { agentType: otherAgentType(name) })", false],
    // A name bound once to a literal is that literal (integrations/shared/service-agent.mjs, realm @nick/craft, node #397).
    ["const T = 'craft:rust-reviewer'\nagent('p', { agentType: T })", true],
    ["const T = 'rust-reviewer'\nagent('p', { agentType: T })", false],
    ["const T = 'craft:nobody'\nagent('p', { agentType: T })", false],
    ["const T = pick()\nagent('p', { agentType: T })", false],
    // A `let` or `var` binds only while nothing assigns it; never assigned it binds, as the bundler writes a `const`.
    ["var T = 'craft:rust-reviewer'\nagent('p', { agentType: T })", true],
    ["let T = 'craft:rust-reviewer'\nT = 'rust-reviewer'\nagent('p', { agentType: T })", false],
    ["var T = 'craft:rust-reviewer'\nT += ''\nagent('p', { agentType: T })", false],
    ["let T = 'craft:rust-reviewer'\n;[T] = pick()\nagent('p', { agentType: T })", false],
    ["let T = 'craft:rust-reviewer'\n;({ T } = pick())\nagent('p', { agentType: T })", false],
    ["let T = 'craft:rust-reviewer'\nfor (T of pick()) {}\nagent('p', { agentType: T })", false],
    ["const T = 'craft:rust-reviewer'\nconst o = {}\no.T = 'x'\nagent('p', { agentType: T })", true],
    ["let T = 'craft:rust-reviewer'\nfunction f() { const T = 'x' }\nagent('p', { agentType: T })", false],
    ["agent('p', { agentType: UNBOUND })", false],
    ["const p = { reviewerAgent: 'rust-reviewer' }", true],
    ["agent('p', { agentType: profile.reviewerAgent })", false],
    ["const p = { label: 'rust-reviewer' }", true],
    // Only the agent-type keys the engines use are read as one: another `…Agent` property is not a launch.
    ["const h = { userAgent: 'Mozilla/5.0' }", true],
    ["const h = { 'userAgent': ua() }", true],
    ["agent('p', { agentType: h.userAgent })", false],
    // `workflow` handed on by alias or inside an object is a launch the check cannot read: refused whatever it names.
    ["const wf = workflow; await wf('review', {})", false],
    ["const wf = workflow; await wf('craft:review', {})", false],
    ['let wf; wf = workflow', false],
    ["await launch({ workflow }, 'review')", false],
    ["await launch({ run: workflow }, 'review')", false],
    ["const o = { workflow: 1 }; o.workflow = 2; function f(workflow) { return workflow('craft:review') }", true],
  ]
  for (const [body, ok] of cases) assert.equal(problems(wrap(body)).length === 0, ok, body)
})

// The gate's inventory: no launch site found anywhere is a check that saw nothing, not a pass.
test('an inventory with no launch site fails closed, and an aliased-only launch is refused', () => {
  const t = /** @type {NonNullable<typeof ts>} */ (ts)
  const none = launchProblems(t, [{ f: 'w.js', src: wrap('return 1') }], KNOWN)
  assert.equal(none.seen, 0)
  assert.equal(none.problems.length, 1)
  assert.match(none.problems[0] ?? '', /no launch site/)
  const aliased = launchProblems(t, [{ f: 'w.js', src: wrap("const wf = workflow\nreturn await wf('review', {})") }], KNOWN)
  assert.deepEqual(
    aliased.problems.map(p => p.replace(/ ::.*/, '')),
    ['w.js:2'],
  )
  const sound = launchProblems(t, [{ f: 'w.js', src: wrap("return await workflow('craft:review', {})") }], KNOWN)
  assert.deepEqual(sound, { seen: 1, problems: [] })
  assert.deepEqual(launchProblems(t, engines, KNOWN).problems, [], 'the shipped engines pass')
})

// The keys are the engines' own: every property in a shipped engine whose value names this plugin's agent is
// one of them, so a new key cannot ship unchecked behind the narrowed set.
test('every engine property that names a plugin agent is an agent-type key the check reads', () => {
  const t = /** @type {NonNullable<typeof ts>} */ (ts)
  /** @type {Set<string>} */
  const used = new Set()
  for (const { src } of engines) {
    const sf = t.createSourceFile('e.js', src, t.ScriptTarget.Latest, true, t.ScriptKind.JS)
    /** @param {import('typescript').Node} n */
    const visit = n => {
      if (
        t.isPropertyAssignment(n) &&
        t.isStringLiteralLike(n.initializer) &&
        n.initializer.text.startsWith(`${KNOWN.plugin}:`) &&
        KNOWN.agents.has(n.initializer.text.slice(KNOWN.plugin.length + 1)) &&
        (t.isIdentifier(n.name) || t.isStringLiteral(n.name))
      )
        used.add(n.name.text)
      t.forEachChild(n, visit)
    }
    visit(sf)
  }
  assert.ok(used.size > 0, 'premise: the engines name plugin agents')
  assert.deepEqual(
    [...used].filter(k => !AGENT_KEYS.has(k)),
    [],
  )
  assert.deepEqual(
    [...AGENT_KEYS].filter(k => !used.has(k)),
    [],
    'no key is read that no engine uses',
  )
})

test('the service agent type is bound once in each engine that uses it, to the agent it ships', () => {
  const bound = /SERVICE_AGENT_TYPE\s*=\s*"craft:engine-service"/
  const users = engines.filter(e => bound.test(e.src))
  assert.ok(users.length >= 2, `premise: the engines bind it: ${users.map(e => e.f).join(', ')}`)
  for (const { f, src } of users) {
    assert.ok(
      sites(src).some(s => s.text === 'SERVICE_AGENT_TYPE'),
      `${f} launches through it`,
    )
    assert.ok(problems(src.replace(bound, 'SERVICE_AGENT_TYPE = "Explore"')).length >= 1, `${f}: a name the plugin does not ship is refused`)
    assert.ok(problems(src.replace(bound, 'SERVICE_AGENT_TYPE = someName')).length >= 1, `${f}: a non-literal is refused`)
  }
})
