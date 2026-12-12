// The frontmatter reader of craft's own Markdown files (frontmatter.ts): a nested map's key holding a group of
// patterns, the keys after it at its own indent back on the map — the shape agents/memory-recall.md spells its
// `permission` in (realm @nick/craft, node #923).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { parseMarkdown } from './frontmatter.ts'

test('a key after a pattern group is the map’s own again, not one more pattern of the group', () => {
  const text = [
    '---',
    'permission:',
    '  read:',
    "    '*': allow",
    "    '*.env': deny",
    '  external_directory: deny',
    '  edit:',
    "    '*': ask",
    '  bash: deny',
    'mode: all',
    '---',
    'Body.',
  ].join('\n')
  const { data, body } = parseMarkdown(text)
  assert.deepEqual(data['permission'], {
    read: { '*': 'allow', '*.env': 'deny' },
    external_directory: 'deny',
    edit: { '*': 'ask' },
    bash: 'deny',
  })
  assert.equal(data['mode'], 'all')
  assert.equal(body, 'Body.')
})
