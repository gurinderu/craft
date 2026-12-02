// The light re-review after fixes (skills/addressing-findings, step 7; realm @nick/craft, node #12): with the commit
// the addressed review was made on as `base` and `fresh`, craft:review's lenses diff exactly base...HEAD, the fix
// commits, even when an older run on the branch could be chained to. Without `fresh` it chains to that run's head.
// Executed through the engine harness: the lens prompts carry the diff range each lens is told to run.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'

// base...HEAD is the fix commits only while no merge sits between: a trunk merged in after the review rides along.
// The engine harness scripts git's answers, so a merged history is not observable here; the guard is the session's
// step before the run, checked in the skill that holds it. The hooks carry no rule of their own (realm @nick/craft,
// node #854): the re-review nudge sends the session to the entry skill, which routes it to step 7.
test('step 7 checks for a merge since the reviewed commit before a light re-review, and the hook nudge sends the session to the entry skill', () => {
  const skill = fs.readFileSync(new URL('../../skills/addressing-findings/SKILL.md', import.meta.url), 'utf8')
  const step7 = skill.slice(skill.indexOf('7. Re-review'), skill.indexOf('\n8. '))
  assert.match(step7, /--is-ancestor <that commit> HEAD`[\s\S]*`git rev-list --merges <that commit>\.\.HEAD`[\s\S]*ask[\s\S]*the human/)
  assert.match(step7, /`base: <trunk>`, still `fresh: true`/)
  // The prompt hook's re-review nudge, in each harness's words: the craft binary's, as its parity cases hold it.
  const cases = JSON.parse(fs.readFileSync(new URL('../../content/parity/hook-cases.json', import.meta.url), 'utf8')).cases
  const nudges = cases.filter((/** @type {{ entry: { reason?: string } | null }} */ c) => c.entry?.reason === 're-review-nudge')
  assert.deepEqual([...new Set(nudges.map((/** @type {{ entry: { harness: string } }} */ c) => c.entry.harness))].sort(), ['claude-code', 'codex'])
  for (const c of nudges) {
    assert.match(c.stdout, /follow the craft:craft skill/)
    assert.doesNotMatch(c.stdout, /fresh|depth|merge/)
  }
})

// A re-review round over fix commits runs at depth light (the diff-scoped lenses once, Medium and above verified,
// every prior the chain left open adjudicated whatever the depth), fresh from the reviewed commit or chained to the
// branch's last craft:review round; full depth is for a first review and the final full review.
test('step 7, chained or fresh, and the review skills each host routes to run the re-review at depth light', () => {
  const skill = fs.readFileSync(new URL('../../skills/addressing-findings/SKILL.md', import.meta.url), 'utf8')
  const step7 = skill.slice(skill.indexOf('7. Re-review'), skill.indexOf('\n8. '))
  assert.match(step7, /`\{ base: <that commit>, fresh: true, delta: true, fullEvery: 0, depth: 'light', extraLenses: \[\] \}`/)
  assert.match(step7, /chain to that run with `\{ base: <trunk>, fullEvery: 0, depth: 'light', extraLenses: \[\] \}`/)
  // Codex's and pi's routes: their review skill's re-review flags, which the entry skill names.
  for (const rel of ['../../skills/codex-review/SKILL.md', '../pi/skills/craft-review/SKILL.md']) {
    assert.match(fs.readFileSync(new URL(rel, import.meta.url), 'utf8'), /--full-every 0 --depth light --extra-lenses off/, rel)
  }
  for (const rel of ['../../skills/craft/codex.md', '../pi/skills/craft/SKILL.md']) {
    assert.match(fs.readFileSync(new URL(rel, import.meta.url), 'utf8'), /re-review of fix commits is the same/, rel)
  }
})
