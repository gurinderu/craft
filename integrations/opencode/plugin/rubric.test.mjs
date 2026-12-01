import { test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, realpathSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { auditRubric } from './rubric.ts'

test('a linked plugin uses its real installation, including when only one of two required files is installed', async () => {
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
    const prepare = () => auditRubric(job, pathToFileURL(link).href)
    const notRun = { label: 'review', ok: false, text: `rubric not read: ${missing}\nVERDICT: INCOMPLETE` }
    assert.deepEqual(await prepare(), notRun)
    mkdirSync(dirname(missing), { recursive: true })
    mkdirSync(missing)
    assert.deepEqual(await prepare(), notRun, 'a directory is not a rubric file')
    rmSync(missing, { recursive: true })
    symlinkSync(projectCopy, missing)
    assert.deepEqual(await prepare(), notRun, 'a linked project copy is not an installed rule')
    rmSync(missing)
    writeFileSync(missing, 'fixture')
    const ready = await prepare()
    assert.ok('prompt' in ready, 'the brief is ready')
    const prompt = ready.prompt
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

test(
  'a check that needs no rubric is ready as it came, and a lookup that fails or never answers reports only its own check (issue 587)',
  { timeout: 5000 },
  async () => {
    const tool = { label: 'build-matrix', agent: '', prompt: 'Check the build.' }
    assert.deepEqual(await auditRubric({ ...tool, skills: [] }), tool)
    const job = { label: 'review', agent: 'rust-reviewer', prompt: 'Task.', skills: ['rust-review'] }
    /** @type {import('./rubric.ts').RubricReader} */
    const stalled = { realpath: p => Promise.resolve(p), access: () => new Promise(() => {}), stat: () => new Promise(() => {}) }
    const started = Date.now()
    const late = await auditRubric(job, import.meta.url, stalled, 40)
    assert.ok(Date.now() - started < 2000, 'the deadline bounds the wait')
    assert.equal('prompt' in late, false)
    assert.match('text' in late ? late.text : '', /^rubric not read: \S+rust-review\/SKILL\.md \(no answer within 40 ms\)\nVERDICT: INCOMPLETE$/)
    /** @type {import('./rubric.ts').RubricReader} */
    const broken = { ...stalled, realpath: () => Promise.reject(new Error('EIO')) }
    const failed = await auditRubric(job, import.meta.url, broken, 1000)
    assert.match('text' in failed ? failed.text : '', /^rubric not read: \S+rubric\.test\.mjs \(EIO\)\nVERDICT: INCOMPLETE$/)
  },
)
