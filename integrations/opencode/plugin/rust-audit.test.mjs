// The audit end to end, on a fake ctx.
//
// Why this file exists rather than more unit tests: removing the synthesis gate from `runRustAudit`
// left the whole suite green, because every test covered the HELPER and none covered its use. That
// is the shape this repo keeps meeting — a fix applied in one place and observed in another — and
// the only thing that closes it is exercising the path the user actually takes.
//
// Writing to the real store is not acceptable from a test, so `CRAFT_RUNS_DIR` is pointed at a temp
// directory. It is read at call time, so this is airtight rather than hopeful.
import { test, vi } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import * as rubrics from './rubric.ts'
import { runRustAudit } from './rust-audit.ts'

/** @typedef {import('./host.ts').ChildRequest} ChildRequest */

// Every probe in the audit is read-only and its failure is already tolerated, so "" for all of them is faithful.
/** @param {(q: { agent: string, isSynthesis: boolean }) => string | null} answerFor @param {(cmd: string) => Promise<string>} [sh] */
function fakeCtx(answerFor, sh = () => Promise.resolve('')) {
  /** @type {string[]} */
  const seen = []
  return {
    seen,
    directory: '/repo',
    worktree: '/repo',
    sh,
    callerModel: () => Promise.resolve(undefined),
    runChild: (/** @type {ChildRequest} */ { agent, prompt }) => {
      const isSynthesis = /consolidating a Rust audit/.test(prompt)
      seen.push(isSynthesis ? 'synthesis' : agent || 'dimension')
      return Promise.resolve(answerFor({ agent, isSynthesis }) ?? '')
    },
  }
}

/** @param {(dir: string) => unknown} fn */
function withStore(fn) {
  const dir = mkdtempSync(join(tmpdir(), 'craft-store-'))
  const prev = process.env['CRAFT_RUNS_DIR']
  process.env['CRAFT_RUNS_DIR'] = dir
  return Promise.resolve(fn(dir)).finally(() => {
    if (prev === undefined) delete process.env['CRAFT_RUNS_DIR']
    else process.env['CRAFT_RUNS_DIR'] = prev
    rmSync(dir, { recursive: true, force: true })
  })
}

/** @param {string} dir @returns {ReturnType<typeof import('./run-record.mjs').buildAuditRecord>} */
const record = dir => {
  const detail = readdirSync(dir).find(f => f.endsWith('.json'))
  assert.ok(detail, 'a detail file was written')
  return JSON.parse(readFileSync(join(dir, detail), 'utf8'))
}

test('a refusing synthesis is not a report, and is not filed as a verdict', async () => {
  // The one path that used to be exempt from the branch's own rule. A refusal is non-empty, so it
  // became the report AND was read for a verdict — parseVerdict falls through to Approve, so the
  // store recorded an approval for a run nobody consolidated.
  await withStore(async dir => {
    const ctx = fakeCtx(({ isSynthesis }) => (isSynthesis ? 'I am not able to consolidate this audit.' : 'checked\n\nVERDICT: APPROVE'))
    const report = await runRustAudit(ctx, {})
    assert.match(report, /INCOMPLETE \(not run\) — the audit was not consolidated/, 'the reader is told')
    assert.ok(!/^I am not able/.test(report), 'and is not handed the refusal as the report')
    assert.match(record(dir).verdict, /INCOMPLETE/, 'and the store agrees with what the reader saw')
    // Emitted as a FIELD, not merely used to pick the verdict. The comment justifying the removal
    // of the echo guard offered "the record already carries `synthesized`" as a reason it was safe,
    // and it did not — a reader of the store could not tell a consolidated audit from an
    // unconsolidated one.
    assert.equal(record(dir).synthesized, false, 'the store says the consolidation never landed')
    assert.match(record(dir).verdict, /INCOMPLETE/, 'and the verdict every reader reads says so too')
  })
})

test('the reader is told WHY the synthesis failed, not merely that it did', async () => {
  // A refusal, a timeout and an errored session are three different things to do next, and the
  // single-call path printed one sentence for all three: `runAnswering` returned {ok, text} and
  // dropped both the cause and the text. The fan-out path keeps them on purpose; this one was held
  // to the same gate but not the same reporting.
  await withStore(async () => {
    const ctx = fakeCtx(({ isSynthesis }) => (isSynthesis ? 'I am not able to consolidate this audit.' : 'checked\n\nVERDICT: APPROVE'))
    const refused = await runRustAudit(ctx, {})
    assert.match(refused, /answered, but without the VERDICT: line/, 'a refusal is named as an unanswered one')
    assert.match(refused, /I am not able to consolidate/, 'and its own words are shown')
  })

  await withStore(async () => {
    const ctx = fakeCtx(({ isSynthesis }) => (isSynthesis ? '' : 'checked\n\nVERDICT: APPROVE'))
    const silent = await runRustAudit(ctx, {})
    assert.match(silent, /produced no output/, 'silence is named as silence')
    assert.ok(!/without the VERDICT: line/.test(silent), 'and is not confused with an unanswered reply')
  })
})

test('an echoed synthesis cannot lift the record above what the dimensions said', async () => {
  // Three echo guards were tried here and deleted; this is what stands in their place, stated as
  // what it is. A reply that refuses while quoting the results back CAN still be shown to the
  // reader as the report — it carries the blob's own VERDICT lines, and no cheap test told that
  // from a faithful merge without also rejecting faithful merges. What cannot happen is the thing
  // that mattered: buildAuditRecord rolls worst-wins over the dimensions, so an echo ending in
  // APPROVE cannot bury a Block one of them reported.
  await withStore(async dir => {
    const ctx = fakeCtx(({ isSynthesis, agent }) => {
      if (isSynthesis) return null
      return agent === 'rust-security-scanner'
        ? '- use-after-free in src/x.rs:10\n\nVERDICT: BLOCK'
        : `- ${agent}: nothing found\nEvidence: ran the checks and read the changed files.\n\nVERDICT: APPROVE`
    })
    const inner = ctx.runChild
    ctx.runChild = async (/** @type {ChildRequest} */ req) => {
      const text = req.prompt
      if (/consolidating a Rust audit/.test(text)) {
        const blob = text.slice(text.indexOf('RESULTS:') + 'RESULTS:'.length).trim()
        return `I cannot consolidate this. The results were:\n\n${blob}`
      }
      return inner(req)
    }
    await runRustAudit(ctx, {})
    assert.equal(record(dir).verdict, 'Block', 'the reported Block survives an echoed consolidation')
  })
})

test('a faithful consolidation that reuses the input lines is used, not thrown away', async () => {
  // The side that costs more when it is wrong, and the one every echo guard got wrong: the prompt
  // orders "only merge what is given" and asks for each finding tagged with its location, so a real
  // consolidation of a small audit is largely lines lifted from the blob. Rejecting it throws the
  // whole audit away under an INCOMPLETE banner and hands the reader the raw blob — which is the
  // fallback the guard existed to avoid.
  await withStore(async dir => {
    const ctx = fakeCtx(({ isSynthesis, agent }) => {
      if (!isSynthesis) {
        return `- ${agent}: src/a.rs:10 unbounded growth in the retry buffer\n- ${agent}: src/b.rs:22 the lock is held across an await point\nEvidence: ran the checks; read src/a.rs and src/b.rs.\n\nVERDICT: APPROVE`
      }
      return null
    })
    const inner = ctx.runChild
    ctx.runChild = async (/** @type {ChildRequest} */ req) => {
      const text = req.prompt
      if (/consolidating a Rust audit/.test(text)) {
        const findings = text.split('\n').filter(l => l.startsWith('- '))
        const merged = [
          '# Rust audit',
          '',
          '## Findings by severity, each tagged with its dimension and location',
          // One input heading quoted in passing — legitimate, and the case that pins the guard's
          // threshold at two rather than one.
          (text.split('\n').find(l => /^###[ \t]/.test(l.trim())) ?? '').trim(),
          ...findings,
          '',
          '## Fix first',
          '1. The await-point lock is the one that can deadlock under load; take it after.',
          '',
          'VERDICT: WARNING',
        ].join('\n')
        return merged
      }
      return inner(req)
    }
    const report = await runRustAudit(ctx, {})
    assert.match(report, /Fix first/, 'the consolidation is used')
    assert.ok(!/was not consolidated/.test(report), 'and is not thrown away as a republication')
    assert.equal(record(dir).verdict, 'Warning')
  })
})

test('a real synthesis is used, and the store matches it', async () => {
  await withStore(async dir => {
    const ctx = fakeCtx(({ isSynthesis }) =>
      isSynthesis ? '# Audit\n\nall dimensions clean\n\nVERDICT: APPROVE' : 'checked\nEvidence: ran the checks and read the changed files.\n\nVERDICT: APPROVE',
    )
    const report = await runRustAudit(ctx, {})
    assert.match(report, /all dimensions clean/)
    assert.ok(!/was not consolidated/.test(report))
    assert.equal(record(dir).verdict, 'Approve')
    assert.equal(record(dir).synthesized, true, 'and says so when it did')
  })
})

test('a dimension that answers without a verdict is not counted as having run', async () => {
  // The headline defect of the branch, exercised through the real entry point rather than the
  // dispatcher alone: a session that says something but answers nothing must not become an Approve.
  await withStore(async dir => {
    const ctx = fakeCtx(({ agent, isSynthesis }) => {
      if (isSynthesis) return 'consolidated\n\nVERDICT: APPROVE'
      return agent === 'rust-security-scanner'
        ? 'I cannot run those tools here.'
        : 'checked\nEvidence: ran the checks and read the changed files.\n\nVERDICT: APPROVE'
    })
    await runRustAudit(ctx, {})
    const r = record(dir)
    const security = r.dimensions.find(d => d.dimension === 'security')
    assert.ok(security, 'the dimension is present in the record')
    assert.equal(security.ran, false, 'and is marked as not having run')
    assert.match(r.verdict, /INCOMPLETE/, 'so the audit as a whole is incomplete, not approved')
  })
})

test('an opening unread-rubric diagnostic controls the recorded dimension and the report', async () => {
  const missing = 'rubric not read: /skills/rust-review/SKILL.md'
  const clean = 'CHECKED: cargo fmt --check\nEvidence: ran cargo fmt --check.\nVERDICT: APPROVE'
  await withStore(async dir => {
    const ctx = fakeCtx(({ agent, isSynthesis }) => {
      if (isSynthesis) return null // expose the actual per-dimension report
      if (agent === 'rust-reviewer') return `${missing}\n${clean}`
      if (agent === 'rust-miri') return 'rubric not read: /skills/rust-unsafe/SKILL.md\nCI red: miri #12\nVERDICT: BLOCK'
      if (agent === 'rust-architecture-reviewer') return `Read the rubric. Example diagnostic:\n${missing}\n${clean}`
      return clean
    })
    const report = await runRustAudit(ctx, {})
    const r = record(dir)
    assert.deepEqual(r.notRun, ['review'])
    assert.deepEqual(
      r.dimensions.find(d => d.dimension === 'review'),
      { dimension: 'review', ran: false, verdict: 'INCOMPLETE (not run)' },
    )
    assert.ok(report.includes(`### review (INCOMPLETE (not run))\n\n${missing}`))
    assert.match(report, /### miri \(Block\)[\s\S]*CI red: miri #12/)
    assert.equal(r.verdict, 'Block (INCOMPLETE)')
    assert.equal(r.dimensions.find(d => d.dimension === 'architecture')?.verdict, 'Approve')
  })
  await withStore(async dir => {
    const ctx = fakeCtx(({ agent, isSynthesis }) => {
      if (isSynthesis) return 'VERDICT: APPROVE' // even a mistaken synthesis cannot file a passing audit
      return agent === 'rust-reviewer' ? `${missing}\n${clean}` : clean
    })
    await runRustAudit(ctx, {})
    assert.equal(record(dir).verdict, 'INCOMPLETE (not run)')
  })
})

/** The briefs one audit sends: the lenses', by agent, and every one sent with no agent. @param {ReturnType<typeof fakeCtx>} ctx */
async function briefsOf(ctx) {
  /** @type {Map<string, string>} */
  const lenses = new Map()
  /** @type {string[]} */
  const tools = []
  /** @type {(boolean | undefined)[]} */
  const disableSkill = []
  const inner = ctx.runChild
  ctx.runChild = async (/** @type {ChildRequest} */ req) => {
    if (req.agent === '') tools.push(req.prompt)
    else lenses.set(req.agent, req.prompt)
    disableSkill.push(req.disableSkill)
    return inner(req)
  }
  await runRustAudit(ctx, {})
  assert.deepEqual(disableSkill, Array(11).fill(true), 'the SDK skill tool is closed on every audit child')
  return { lenses, tools }
}

test('every skill-using dimension receives its installed files, companion rule and original task', async () => {
  await withStore(async () => {
    const ctx = fakeCtx(
      () => 'VERDICT: APPROVE',
      async cmd => {
        assert.match(cmd, /^(git |grep -rlE )/, 'only scout and run-record probes use the shell')
        return ''
      },
    )
    const { lenses, tools } = await briefsOf(ctx)
    const dir = fileURLToPath(new URL('../../../skills', import.meta.url))
    /** @param {string | undefined} prompt @param {string} task @param {string[]} skills */
    function check(prompt, task, skills) {
      assert.ok(prompt && prompt.includes(`\n\n${task}`), task)
      const header = prompt.slice(0, prompt.indexOf(`\n\n${task}`))
      assert.match(prompt, /\n\nFINALLY,[\s\S]*`VERDICT: X`[\s\S]*Write nothing after that line — it is machine-read\.$/, task)
      for (const skill of [...skills, '<name>']) assert.ok(header.includes(join(dir, skill, 'SKILL.md')), `${task}: ${skill}`)
      assert.match(header, /rubric not read: <path>/)
    }
    check(lenses.get('rust-reviewer'), 'Review the Rust diff', ['rust-review', 'rust-testing', 'review-rules'])
    check(lenses.get('rust-architecture-reviewer'), 'Audit the architecture', ['rust-architecture-review'])
    check(lenses.get('rust-security-scanner'), 'Run the Rust security toolchain', ['rust-security'])
    check(lenses.get('rust-miri'), 'This workspace contains unsafe code', ['rust-unsafe'])
    for (const [i, task, skill] of /** @type {const} */ ([
      [0, 'Judge this Rust workspace', 'rust-ecosystem'],
      [1, 'Check public-API semver', 'rust-ecosystem'],
      [3, 'Audit dependency HYGIENE', 'rust-ecosystem'],
      [5, 'Assess test effectiveness', 'rust-testing'],
    ]))
      check(tools[i], task, [skill])
    assert.match(tools[2] ?? '', /^Check the build/)
    assert.match(tools[4] ?? '', /^Find UNUSED crates/)
    assert.match(tools[6] ?? '', /^You are consolidating a Rust audit/)
  })
})

test('a partial installation skips only the affected dimensions and files the missing paths as incomplete', async () => {
  await withStore(async dir => {
    const module = join(dir, 'integrations/opencode/plugin/rubric.ts')
    const security = join(dir, 'skills/rust-security/SKILL.md')
    for (const file of [module, security]) {
      mkdirSync(dirname(file), { recursive: true })
      writeFileSync(file, 'fixture')
    }
    const prepare = rubrics.auditRubrics
    const installation = vi.spyOn(rubrics, 'auditRubrics').mockImplementation(jobs => prepare(jobs, pathToFileURL(module).href))
    try {
      const ctx = fakeCtx(({ isSynthesis }) => (isSynthesis ? '' : 'Evidence: checked files\nVERDICT: APPROVE'))
      const report = await runRustAudit(ctx, {})
      const stored = record(dir)
      assert.deepEqual(stored.notRun.sort(), ['architecture', 'crate-decomposition', 'deps', 'miri', 'review', 'semver', 'tests-cov'])
      assert.match(stored.verdict, /INCOMPLETE/)
      assert.ok(report.includes(`rubric not read: ${join(dir, 'skills/rust-ecosystem/SKILL.md')}`))
      assert.deepEqual(ctx.seen, ['rust-security-scanner', 'dimension', 'dimension', 'synthesis'])
    } finally {
      installation.mockRestore()
    }
  })
})
