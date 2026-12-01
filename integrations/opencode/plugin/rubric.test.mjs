import { test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { auditRubrics } from './rubric.ts'

test('a linked plugin uses its real installation, including when only one of two required files is installed', () => {
  const tmp = realpathSync(mkdtempSync(join(tmpdir(), 'craft-audit-rubric-')))
  try {
    const install = join(tmp, 'craft install')
    const entry = join(install, 'integrations/opencode/plugin/index.ts')
    const link = join(tmp, 'project/.opencode/plugins/craft-rust.ts')
    const rules = join(install, 'skills')
    const review = join(rules, 'rust-review/SKILL.md')
    const missing = join(rules, 'rust-testing/SKILL.md')
    const projectCopy = join(tmp, 'project/.opencode/skills/rust-testing/SKILL.md')
    for (const file of [entry, review, projectCopy]) {
      mkdirSync(dirname(file), { recursive: true })
      writeFileSync(file, 'fixture')
    }
    mkdirSync(dirname(link), { recursive: true })
    symlinkSync(entry, link)
    const job = { label: 'review', agent: 'rust-reviewer', prompt: 'Original task.\n\nOriginal conclusion.', skills: ['rust-review', 'rust-testing'] }
    const prepare = () => auditRubrics([job], pathToFileURL(link).href)
    assert.deepEqual(prepare().ready, [])
    assert.deepEqual(prepare().notRun, [{ label: 'review', ok: false, text: `rubric not read: ${missing}\nVERDICT: INCOMPLETE` }])
    mkdirSync(dirname(missing), { recursive: true })
    mkdirSync(missing)
    assert.deepEqual(prepare().ready, [], 'a directory is not a rubric file')
    rmSync(missing, { recursive: true })
    symlinkSync(projectCopy, missing)
    assert.deepEqual(prepare().ready, [], 'a linked project copy is not an installed rule')
    rmSync(missing)
    writeFileSync(missing, 'fixture')
    const { ready, notRun } = prepare()
    assert.deepEqual(notRun, [])
    const prompt = ready[0]?.prompt ?? ''
    for (const path of [review, missing, join(rules, '<name>/SKILL.md')]) assert.ok(prompt.includes(path), path)
    assert.ok(prompt.endsWith(`\n\n${job.prompt}`))
    assert.match(prompt, /never use.*project.*skill tool/i)
    assert.match(prompt, /rubric not read: <path>/)
    assert.match(prompt, /linked rule files relative to their installed skill/)
    assert.match(prompt, /VERDICT: INCOMPLETE/)
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
})
