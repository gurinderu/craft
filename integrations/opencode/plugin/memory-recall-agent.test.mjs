// The memory recall's own agent (agents/memory-recall.md): read-only like review-task, but with the memory store's
// tools — the MCP servers' and the plugins' — that review-task cuts, read as the plugin registers it on 2.x
// (plugin-content.ts) and as 1.x reads the file.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseMarkdown } from './frontmatter.ts'
import { permissionsOf } from './plugin-content.ts'

const FILE = path.join(path.dirname(fileURLToPath(import.meta.url)), '..', 'agents', 'memory-recall.md')
const { data, body } = parseMarkdown(fs.readFileSync(FILE, 'utf8'))
const tools = /** @type {Record<string, unknown>} */ (data['tools'])

const DENIED = ['write', 'edit', 'patch', 'task', 'bash', 'shell', 'webfetch', 'review', 'triage-findings', 'audit', 'execute']

test('it is a hidden agent `opencode run --agent` runs as named, with no model of its own', () => {
  assert.equal(data['mode'], 'all')
  assert.equal(data['hidden'], true)
  assert.equal(data['model'], undefined)
  assert.ok(typeof data['description'] === 'string' && data['description'].length > 0)
  assert.match(body, /READ ONLY|read-only/i)
})

test('it writes nothing and runs nothing: edits, patches, subagents, the shell, the web and craft’s own tools are off', () => {
  for (const name of DENIED) assert.equal(tools[name], false, name)
})

test('the store’s tools reach it: no wildcard is closed, and read, glob, grep and skill stay on', () => {
  for (const [name, on] of Object.entries(tools)) assert.ok(on === false && !name.includes('*'), `${name}: ${String(on)}`)
  for (const name of ['read', 'glob', 'grep', 'skill']) assert.equal(tools[name], undefined, name)
})

test('on 2.x its rules deny editing, subagents and the shell, and no rule names a store tool', () => {
  const rules = permissionsOf(data)
  const denied = new Set(rules.filter(r => r.effect === 'deny').map(r => r.action))
  for (const action of ['edit', 'subagent', 'shell', 'webfetch', 'review', 'triage-findings', 'audit', 'execute']) assert.ok(denied.has(action), action)
  for (const r of rules) assert.ok(!/[*_]/.test(r.action) || r.action === 'external_directory', r.action)
  assert.ok(rules.some(r => r.action === 'external_directory' && r.effect === 'allow'))
})
