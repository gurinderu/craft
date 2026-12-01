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
import fs from 'node:fs/promises'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import * as rubrics from './rubric.ts'
import { parseVerdict } from './run-record.mjs'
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
    assert.equal(parseVerdict(report), 'INCOMPLETE (not run)', "the report's last VERDICT line is the record's, not the last dimension's")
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
    assert.equal(report, '# Audit\n\nall dimensions clean\n\nVERDICT: APPROVE', 'a report the record agrees with is returned as it came')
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
    assert.match(report, /### miri \(Block; rubric not read\)[\s\S]*CI red: miri #12/)
    assert.deepEqual(r.rubricNotRead, ['miri'])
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

/** The verdict a reader of the returned report reads: its last `VERDICT:` line. @param {string} report */
const shownVerdict = report => parseVerdict(report)
/** The verdict token the record's verdict leads with. @param {string} verdict */
const leading = verdict => (verdict.startsWith('INCOMPLETE') ? 'INCOMPLETE (not run)' : verdict.replace(/ \(INCOMPLETE\)$/, ''))

test('the returned report agrees with the saved verdict when an unread rubric meets a passing synthesis (issue 580)', async () => {
  const clean = 'Evidence: ran cargo fmt --check.\nVERDICT: APPROVE'
  await withStore(async dir => {
    const ctx = fakeCtx(({ agent, isSynthesis }) => {
      if (isSynthesis) return 'VERDICT: APPROVE'
      return agent === 'rust-reviewer' ? `rubric not read: /skills/rust-review/SKILL.md\n${clean}` : clean
    })
    const report = await runRustAudit(ctx, {})
    const r = record(dir)
    assert.equal(r.verdict, 'INCOMPLETE (not run)')
    assert.equal(shownVerdict(report), 'INCOMPLETE (not run)', 'the reader is not handed the approval the record refused')
    assert.match(report, /^- Not run: review$/m, 'and is told which dimension did not run')
  })
})

test('a confirmed Block survives on both surfaces beside a dimension that did not run (issue 580)', async () => {
  const clean = 'Evidence: ran the checks.\nVERDICT: APPROVE'
  await withStore(async dir => {
    const ctx = fakeCtx(({ agent, isSynthesis }) => {
      if (isSynthesis) return 'all clean\n\nVERDICT: APPROVE'
      if (agent === 'rust-reviewer') return null
      return agent === 'rust-security-scanner' ? '- use-after-free in src/x.rs:10\nEvidence: ran cargo-geiger.\nVERDICT: BLOCK' : clean
    })
    const report = await runRustAudit(ctx, {})
    const r = record(dir)
    assert.equal(r.verdict, 'Block (INCOMPLETE)')
    assert.deepEqual(r.notRun, ['review'])
    assert.equal(shownVerdict(report), leading(r.verdict), 'the reader reads the Block the record keeps')
    assert.match(report, /Block \(INCOMPLETE\)/)
    assert.match(report, /^- Not run: review$/m)
  })
})

test('a Block reported beside an unread rubric keeps the Block and marks the unread part of that dimension on both surfaces (issue 580)', async () => {
  const unread = '/skills/rust-review/SKILL.md'
  const clean = 'Evidence: ran the checks.\nVERDICT: APPROVE'
  await withStore(async dir => {
    /** @type {string[]} */
    const synthPrompts = []
    const ctx = fakeCtx(({ agent, isSynthesis }) => {
      if (isSynthesis) return 'CI check #7 is red.\n\nVERDICT: BLOCK'
      return agent === 'rust-reviewer' ? `rubric not read: ${unread}\nCI red: check #7\nVERDICT: BLOCK` : clean
    })
    const inner = ctx.runChild
    ctx.runChild = async (/** @type {ChildRequest} */ req) => {
      if (/consolidating a Rust audit/.test(req.prompt)) synthPrompts.push(req.prompt)
      return inner(req)
    }
    const report = await runRustAudit(ctx, {})
    const r = record(dir)
    assert.equal(r.verdict, 'Block (INCOMPLETE)', 'the Block stands, and the record says its coverage is partial')
    assert.deepEqual([r.notRun, r.incomplete, r.noEvidence], [[], [], []])
    assert.deepEqual(r.rubricNotRead, ['review'])
    assert.deepEqual(
      r.dimensions.find(d => d.dimension === 'review'),
      { dimension: 'review', ran: true, verdict: 'Block', rubricNotRead: unread },
    )
    assert.match(synthPrompts[0] ?? '', /^RUBRIC NOT READ[^\n]*: review$/m, 'the synthesis is told')
    assert.match(synthPrompts[0] ?? '', /### review \(Block; rubric not read\)/)
    assert.equal(shownVerdict(report), 'Block')
    assert.ok(report.includes(`- Rubric not read: review (${unread})`), report)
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
    // Briefs start as their rubrics are read, so they are found by their task, not by their order.
    /** @param {string} task */
    const tool = task => tools.find(p => p.startsWith(task) || p.includes(`\n\n${task}`))
    for (const [task, skill] of /** @type {const} */ ([
      ['Judge this Rust workspace', 'rust-ecosystem'],
      ['Check public-API semver', 'rust-ecosystem'],
      ['Audit dependency HYGIENE', 'rust-ecosystem'],
      ['Assess test effectiveness', 'rust-testing'],
    ]))
      check(tool(task), task, [skill])
    assert.match(tool('Check the build') ?? '', /^Check the build/, 'a check that needs no rubric is sent as it came')
    assert.match(tool('Find UNUSED crates') ?? '', /^Find UNUSED crates/)
    assert.equal(tools.length, 7)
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
    const prepare = rubrics.auditRubric
    const installation = vi.spyOn(rubrics, 'auditRubric').mockImplementation(job => prepare(job, pathToFileURL(module).href))
    try {
      const ctx = fakeCtx(({ isSynthesis }) => (isSynthesis ? '' : 'Evidence: checked files\nVERDICT: APPROVE'))
      const report = await runRustAudit(ctx, {})
      const stored = record(dir)
      assert.deepEqual(stored.notRun.sort(), ['architecture', 'crate-decomposition', 'deps', 'miri', 'review', 'semver', 'tests-cov'])
      assert.match(stored.verdict, /INCOMPLETE/)
      assert.ok(report.includes(`rubric not read: ${join(dir, 'skills/rust-ecosystem/SKILL.md')}`))
      assert.deepEqual([...ctx.seen].sort(), ['dimension', 'dimension', 'rust-security-scanner', 'synthesis'])
      assert.equal(ctx.seen.at(-1), 'synthesis')
    } finally {
      installation.mockRestore()
    }
  })
})

/** A reader of the real installation that holds one file's lookup until `release()`. @param {string} held */
function holding(held) {
  /** @type {() => void} */
  let release = () => {}
  const gate = new Promise(r => {
    release = () => {
      released = true
      r(undefined)
    }
  })
  let waiting = false
  let released = false
  /** @type {import('./rubric.ts').RubricReader} */
  const reader = {
    realpath: async p => {
      if (p.endsWith(held)) {
        waiting = true
        await gate
      }
      return fs.realpath(p)
    },
    access: (p, mode) => fs.access(p, mode),
    stat: p => fs.stat(p),
  }
  return { reader, release: () => release(), waiting: () => waiting, released: () => released }
}

test('a stalled rubric read holds only the check that needs it: a check without a rubric starts first (issue 587)', { timeout: 5000 }, async () => {
  await withStore(async dir => {
    const hold = holding('/skills/rust-review/SKILL.md')
    const prepare = rubrics.auditRubric
    const spy = vi.spyOn(rubrics, 'auditRubric').mockImplementation(job => prepare(job, undefined, hold.reader))
    // Bounded: released by the first check without a rubric, or by this timer, whichever comes first.
    const fallback = setTimeout(hold.release, 1000)
    /** @type {boolean | undefined} */
    let heldWhenToolStarted
    try {
      const ctx = fakeCtx(({ isSynthesis }) => (isSynthesis ? 'merged\n\nVERDICT: APPROVE' : 'Evidence: ran it.\nVERDICT: APPROVE'))
      const inner = ctx.runChild
      ctx.runChild = async (/** @type {ChildRequest} */ req) => {
        if (req.prompt.startsWith('Check the build') && heldWhenToolStarted === undefined) {
          heldWhenToolStarted = !hold.released()
          hold.release()
        }
        return inner(req)
      }
      await runRustAudit(ctx, {})
      assert.equal(heldWhenToolStarted, true, 'the build-matrix check started while the review rubric read was still held')
      assert.equal(hold.waiting(), true, 'and that read was really held')
      assert.equal(record(dir).verdict, 'Approve', 'and the released read let the review run as usual')
    } finally {
      clearTimeout(fallback)
      spy.mockRestore()
    }
  })
})

test('a rubric read that never answers reports only its dependent check not run, within the bound (issue 587)', { timeout: 5000 }, async () => {
  await withStore(async dir => {
    const hold = holding('/skills/rust-review/SKILL.md')
    const prepare = rubrics.auditRubric
    const spy = vi.spyOn(rubrics, 'auditRubric').mockImplementation(job =>
      // The short deadline for the held check alone: the others read the real installation, at whatever speed it has.
      prepare(job, undefined, hold.reader, job.skills?.includes('rust-review') ? 50 : undefined),
    )
    try {
      const ctx = fakeCtx(({ isSynthesis }) => (isSynthesis ? 'merged\n\nVERDICT: APPROVE' : 'Evidence: ran it.\nVERDICT: APPROVE'))
      let synthesis = ''
      const inner = ctx.runChild
      ctx.runChild = async (/** @type {ChildRequest} */ req) => {
        if (/consolidating a Rust audit/.test(req.prompt)) synthesis = req.prompt
        return inner(req)
      }
      const report = await runRustAudit(ctx, {})
      const r = record(dir)
      assert.deepEqual(r.notRun, ['review'], 'only the check whose rubric never answered')
      assert.equal(r.verdict, 'INCOMPLETE (not run)')
      assert.match(synthesis, /### review \(INCOMPLETE \(not run\)\)\n\nrubric not read: \S+\/skills\/rust-review\/SKILL\.md \(no answer within 50 ms\)/)
      assert.match(report, /^- Not run: review$/m)
      assert.equal(ctx.seen.filter(s => s === 'rust-reviewer').length, 0, 'it was never dispatched')
    } finally {
      hold.release()
      spy.mockRestore()
    }
  })
})
