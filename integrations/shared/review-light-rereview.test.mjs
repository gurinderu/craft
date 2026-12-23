// The light re-review after fixes (skills/addressing-findings, step 7; realm @nick/craft, node #12): with the commit
// the addressed review was made on as `base` and `delta`, craft:review chains to the branch's newest earlier round and
// judges again what it left open, its lenses diffing the commits since that round's head; with no earlier round, from
// `base`. No `fresh`: a fresh round would drop that round's open findings (realm @nick/craft, node #982).
// Executed through the engine harness: the lens prompts carry the diff range each lens is told to run.
import { test } from 'vitest'
import assert from 'node:assert/strict'
import fs from 'node:fs'

// base...HEAD is the fix commits only while no merge sits between. A merge of origin's default branch since the review,
// told apart by the binary's own test, keeps the round a chained delta: the binary reads it from a synthetic base and
// names the seam files (realm @nick/craft, nodes #923, #1055); any other merge, no trunk resolved or a delta that
// could not be read from a synthetic base rides along, so the session asks the human, and the whole PR runs only on
// their word. The engine harness scripts git's answers, so a merged history is not observable
// here; the guard is the session's step before the run, checked in the skill that holds it. The hooks carry no rule of their own (realm @nick/craft,
// node #854): the re-review nudge sends the session to the entry skill, which routes it to step 7.
test('step 7 checks for a merge since the reviewed commit before a light re-review, and the hook nudge sends the session to the entry skill', () => {
  const skill = fs.readFileSync(new URL('../../skills/addressing-findings/SKILL.md', import.meta.url), 'utf8')
  const [from, to] = [skill.indexOf('7. Re-review'), skill.indexOf('\n8. ')]
  assert.ok(from >= 0 && to > from, 'the step-7 markers')
  const step7 = skill.slice(from, to)
  assert.match(step7, /--is-ancestor <that commit> HEAD`[\s\S]*`git rev-list --merges --parents <that commit>\.\.HEAD`/)
  const [start, end] = [step7.indexOf('`git rev-list --merges'), step7.indexOf('Both checks come first')]
  assert.ok(start >= 0 && end > start, 'the merge-check markers')
  const merges = step7.slice(start, end)
  // A merge counts as trunk's by the binary's own test (cli/crates/craft-review/src/git/across.rs, `last_brought`):
  // `craft review delta-base` runs it and names the parent; every merged parent must be held by that one.
  assert.match(merges, /review\s+delta-base\s+--base\s+<that\s+commit>`/)
  assert.match(merges, /binary's\s+test\s+\(origin's\s+default\s+branch\s+read\s+locally\)/)
  assert.match(merges, /non-empty\s+`trunk`,\s+a\s+`parent`,\s+no\s+`fallback`/)
  assert.match(merges, /`git merge-base --is-ancestor <it> <that parent>`\s+passes\s+for\s+every\s+non-first\s+parent\s+of\s+each\s+listed\s+merge/)
  assert.match(merges, /a\s+merge\s+of\s+trunk:\s+no\s+question\s+to\s+the\s+human,\s+run\s+the\s+chained\s+light\s+delta\s+below/)
  assert.match(merges, /synthetic\s+base[\s\S]*seam\s+files/)
  assert.match(merges, /any\s+other\s+branch[\s\S]*ask\s+the\s+human/)
  assert.match(merges, /an\s+empty\s+`trunk`[^;]*any\s+parent\s+the\s+reviewed\s+commit\s+is\s+not\s+an\s+ancestor\s+of/)
  assert.match(merges, /a\s+`fallback`[^:]*2\.38[^:]*:\s+the\s+delta\s+then\s+holds\s+every\s+commit\s+the\s+merge\s+brought/)
  assert.match(merges, /`base: <trunk>`,\s+`fullEvery: 1`[^.]*only\s+on\s+the\s+human's\s+word/)
  assert.doesNotMatch(merges, /trunk or another branch merged in since the review|does\s+not\s+set\s+it\s+apart|falls\s+back\s+to\s+the\s+whole\s+delta/)
  // The prompt hook's re-review nudge, in each harness's words: the craft binary's, as its parity cases hold it.
  const cases = JSON.parse(fs.readFileSync(new URL('../../content/parity/hook-cases.json', import.meta.url), 'utf8')).cases
  const nudges = cases.filter((/** @type {{ entry: { reason?: string } | null }} */ c) => c.entry?.reason === 're-review-nudge')
  assert.deepEqual([...new Set(nudges.map((/** @type {{ entry: { harness: string } }} */ c) => c.entry.harness))].sort(), ['claude-code', 'codex'])
  for (const c of nudges) {
    assert.match(c.stdout, /follow the craft:craft skill/)
    assert.doesNotMatch(c.stdout, /fresh|depth|merge/)
  }
})

// No frozen hook text — a case's output, a classified prompt, an OpenCode case — pairs `fresh` with a delta
// re-review: a fresh run whose base is not a round's head starts a new chain (realm @nick/craft, node #1056).
test('no frozen hook text advises a fresh delta re-review', () => {
  const raw = fs.readFileSync(new URL('../../content/parity/hook-cases.json', import.meta.url), 'utf8')
  const texts = raw.split('\n').filter(l => /delta/.test(l))
  for (const t of texts) assert.doesNotMatch(t, /fresh: true|--fresh|\bfresh,|, fresh\b/)
})

// A re-review round over fix commits runs at depth light (the diff-scoped lenses once, Medium and above verified,
// the priors the chain left open that the fixes could have touched adjudicated whatever the depth), chained to the branch's last craft:review round,
// never fresh; full depth is for a first review and the final full review.
test('step 7, chained, and the review skills each host routes to run the re-review at depth light', () => {
  const skill = fs.readFileSync(new URL('../../skills/addressing-findings/SKILL.md', import.meta.url), 'utf8')
  const step7 = skill.slice(skill.indexOf('7. Re-review'), skill.indexOf('\n8. '))
  assert.match(step7, /`\{ base: <that commit>, delta: true, fullEvery: 0, depth: 'light', extraLenses: \[\] \}`/)
  assert.match(step7, /no `fresh`: when the branch has an earlier `craft:review` round/)
  assert.doesNotMatch(step7, /fresh: true|--fresh/)
  // Codex's and pi's review skills list the same flags; their re-review line sends the session through step 7.
  for (const rel of ['../../skills/codex-review/SKILL.md', '../pi/skills/craft-review/SKILL.md']) {
    const line =
      fs
        .readFileSync(new URL(rel, import.meta.url), 'utf8')
        .split('\n')
        .find(l => l.startsWith('- Re-review of fix commits:')) ?? ''
    assert.match(line, /--base <the commit the review was made on> --delta --full-every 0 --depth light --extra-lenses off/, rel)
    assert.doesNotMatch(line, /--fresh --delta/, rel)
    assert.match(
      line,
      /step 7 of `[^`]*addressing-findings[^`]*` says: a merge of origin's default branch since the review keeps this chained delta[^;]*synthetic base[^;]*seam files[^;]*; a merge of any other branch means ask the human first/,
      rel,
    )
    // The whole PR drops `--delta`: at a base on trunk the binary refuses it before anything runs.
    assert.match(
      line,
      /The whole PR \(`--base <trunk> --full-every 1`, without `--delta`, which the binary refuses at that base\) only on the human's word\./,
      rel,
    )
  }
})

// One route for a re-review on every host (realm @nick/craft, node #854): each host's entry body sends it to step 7,
// and step 7 names each host's run and checks for a merge before any of them.
test("every host's entry body routes a re-review of fix commits to step 7, which names each host's run after the merge check", () => {
  const read = (/** @type {string} */ rel) => fs.readFileSync(new URL(rel, import.meta.url), 'utf8')
  const bodies = {
    '../../skills/craft/claude-code.md': '`craft:addressing-findings`',
    '../../skills/craft/codex.md': '`craft:addressing-findings`',
    '../opencode/skills/craft/SKILL.md': 'the `addressing-findings` skill',
    '../pi/skills/craft/SKILL.md': '`skills/addressing-findings`',
  }
  for (const [rel, skill] of Object.entries(bodies)) {
    const rows = read(rel)
      .split('\n')
      .filter(l => /re-review of fix commits/i.test(l))
    assert.deepEqual(rows.length, 1, `${rel}: one route for a re-review of fix commits`)
    assert.ok(rows[0]?.startsWith(`| A re-review of fix commits | step 7 of ${skill}:`), `${rel}: ${String(rows[0])}`)
  }
  const skill = read('../../skills/addressing-findings/SKILL.md')
  const step7 = skill.slice(skill.indexOf('7. Re-review'), skill.indexOf('\n8. '))
  const guard = step7.indexOf('`git rev-list --merges --parents <that commit>..HEAD`')
  assert.ok(guard > 0, 'the merge check')
  assert.match(step7, /Both checks come first on every host\./)
  const after = step7.slice(guard)
  for (const run of [
    /In\s+Claude\s+Code\s+run\s+the\s+`craft:review`\s+workflow/,
    /`--delta --full-every 0 --depth light --extra-lenses off`/,
    /in\s+OpenCode\s+the\s+`review`\s+tool,\s+the\s+flags\s+in\s+its\s+`args`/,
    /in\s+Codex\s+the\s+`craft:codex-review`\s+command/,
    /in\s+pi\s+the\s+`craft_review`\s+tool/,
    /Only\s+when\s+that\s+run\s+cannot\s+start\s+or\s+fails/,
  ]) {
    assert.match(after, run)
  }
  assert.doesNotMatch(step7, /Without the Workflow\s+tool \(Codex, OpenCode\) the re-review is this session's own review pass/)
})

// OpenCode's run recalls a pinned MCP store on its memory-recall agent; Codex's and pi's agents cannot reach one (pi starts
// them with --no-mcp): step 7 passes what the session recalled there, as their skills say.
test("step 7 passes the recalled records to Codex's and pi's re-review when the memory store is MCP", () => {
  const skill = fs.readFileSync(new URL('../../skills/addressing-findings/SKILL.md', import.meta.url), 'utf8')
  const step7 = skill.slice(skill.indexOf('7. Re-review'), skill.indexOf('\n8. '))
  const others = step7.slice(step7.indexOf('On the other hosts'))
  assert.match(others, /OpenCode's\s+run\s+recalls\s+a\s+pinned\s+MCP\s+store\s+on\s+its\s+`memory-recall`\s+agent;\s+pi's\s+and\s+Codex's\s+agents\s+cannot/)
  assert.match(others, /`--no-recall --prior-decisions <file>`/)
  assert.match(others, /`--recall-degraded=<why>`/)
  assert.ok(others.indexOf('--no-recall') < others.search(/Only\s+when\s+that\s+run\s+cannot\s+start\s+or\s+fails/))
})

// Every host's review command/skill/tool description keeps chained light re-review parity (no --fresh
// beside --delta, clarifying how fresh interacts with any non-restart review round).
test('OpenCode command, Claude Code entry, Rust wiring and pi extension stay aligned on chained light re-review', () => {
  const read = (/** @type {string} */ rel) => fs.readFileSync(new URL(rel, import.meta.url), 'utf8')

  const opencode = read('../opencode/commands/craft-review.md')
  assert.match(opencode, /--base <the commit the review was made on>\s+--delta --full-every 0 --depth light --extra-lenses off/)
  assert.match(opencode, /chained to the branch's newest earlier round \(no\s+`--fresh`\)/)
  assert.doesNotMatch(opencode, /--fresh\s+--delta/)

  const claudeCode = read('../../skills/craft/claude-code.md')
  assert.match(claudeCode, /head of any non-restart review round of this branch on `HEAD`'s history/)
  assert.match(claudeCode, /\{ base: <that review's commit>, delta: true, fullEvery: 0, depth: 'light' \}/)
  assert.match(claudeCode, /with no `fresh`/)

  const rustWiring = read('../../skills/addressing-findings/rust.md')
  assert.match(rustWiring, /\{ base: <the commit the review was made on>,\s+delta: true, fullEvery: 0, depth: 'light', extraLenses: \[\] \}/)
  assert.match(rustWiring, /chained to the branch's last `craft:review` round/)
  assert.doesNotMatch(rustWiring, /fresh: true|--fresh/)

  const piExt = read('../pi/pi-extension.mjs')
  assert.match(piExt, /--base <commit> --delta --full-every 0` \(re-review of fix commits, chained to the branch's last round\)/)
  assert.doesNotMatch(piExt, /--fresh\s+--delta/)
})
