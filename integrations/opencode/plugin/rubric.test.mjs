// The briefs the plugin writes the four Rust lens agents name the files of their rubric skills themselves. A lens
// agent has no skill tool: it reads its rubric from the file its brief names, else from `.opencode/skills/<name>/SKILL.md`
// in the project — which `install.sh --global` leaves empty, since it links craft's skills into the config directory.
// A lens held to `rubric not read` judges by nothing (realm @nick/craft, node #714).
import { test } from 'vitest'
import assert from 'node:assert/strict'
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { parseMarkdown } from './frontmatter.ts'
import { shellIn } from './shell.mjs'
import { withRubrics } from './rubric.ts'

/** The repository the plugin ships from: its skills and its agent files are read as they stand in the tree. */
const REPO = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..', '..')

/** @typedef {import('./host.ts').Workspace} Workspace */
/** @typedef {import('./orchestrator.ts').Job} Job */

/** The line that sends an agent to a file. @param {string} name @param {string} file */
const LINE = (name, file) => `The \`${name}\` skill is the file ${file}: read it from there.`

const REVIEW = { label: 'review', agent: 'rust-reviewer', prompt: 'Review the diff.' }

/** A skill file at `dir`, under its skill's name. @param {string} root @param {string} dir */
function skill(root, dir) {
  mkdirSync(join(root, dir), { recursive: true })
  writeFileSync(join(root, dir, 'SKILL.md'), '# rubric\n')
}

/** The workspace `shellIn` reads: the real shell, in `root`. @param {string} root @returns {Workspace} */
const host = root => ({ directory: root, worktree: root, sh: shellIn(root) })

/** A temporary tree, removed afterwards. @param {(root: string) => unknown} fn */
function withRoot(fn) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'craft-rubric-')))
  return Promise.resolve(fn(root)).finally(() => rmSync(root, { recursive: true, force: true }))
}

/**
 * `XDG_CONFIG_HOME` as the probe reads it — `undefined` unsets it — and `HOME`, set when given; both restored.
 * @param {{ XDG_CONFIG_HOME: string | undefined, HOME?: string }} env
 * @param {() => unknown} fn
 */
function withEnv(env, fn) {
  const xdg = process.env['XDG_CONFIG_HOME']
  const home = process.env['HOME']
  if (env.XDG_CONFIG_HOME === undefined) delete process.env['XDG_CONFIG_HOME']
  else process.env['XDG_CONFIG_HOME'] = env.XDG_CONFIG_HOME
  if (env.HOME !== undefined) process.env['HOME'] = env.HOME
  return Promise.resolve(fn()).finally(() => {
    if (xdg === undefined) delete process.env['XDG_CONFIG_HOME']
    else process.env['XDG_CONFIG_HOME'] = xdg
    if (home === undefined) delete process.env['HOME']
    else process.env['HOME'] = home
  })
}

/**
 * A workspace that answers each rubric probe through `answer` and records every command it was asked.
 * @param {(cmd: string) => string} [answer]
 */
function fakeHost(answer = () => '') {
  /** @type {string[]} */
  const asked = []
  return {
    asked,
    host: {
      directory: '/repo',
      worktree: '/repo',
      /** @type {(cmd: string) => Promise<string>} */
      sh: async cmd => {
        asked.push(cmd)
        return answer(cmd)
      },
    },
  }
}

/** The skill a rubric probe asks about, by the file it names. @param {string} cmd */
const askedName = cmd => /rust-[a-z-]+(?=\/SKILL\.md)/.exec(cmd)?.[0] ?? ''

/** What the probe prints for a skill linked wherever it looks. @param {string} cmd */
const linked = cmd => (askedName(cmd) ? `__craft_skill__ /repo/.opencode/skills/${askedName(cmd)}/SKILL.md` : '')

test('a skill in the project is named by its path; a skill that is not there is not named', () =>
  withRoot(async root => {
    skill(root, '.opencode/skills/rust-review')
    await withEnv({ XDG_CONFIG_HOME: join(root, 'none') }, async () => {
      const [job] = await withRubrics(host(root), [REVIEW])
      assert.ok(job, 'one brief comes back per job')
      // rust-testing is the other skill this agent's body names: no file, so no line.
      assert.equal(job.prompt, `${LINE('rust-review', join(root, '.opencode/skills/rust-review/SKILL.md'))}\n\nReview the diff.`)
    })
  }))

test('a skill linked into the config directory — what `install.sh --global` does — is found there', () =>
  withRoot(async root => {
    skill(root, 'project')
    skill(root, 'xdg/opencode/skills/rust-unsafe')
    await withEnv({ XDG_CONFIG_HOME: join(root, 'xdg') }, async () => {
      const [job] = await withRubrics(host(join(root, 'project')), [{ ...REVIEW, agent: 'rust-miri', prompt: 'Run Miri.' }])
      assert.ok(job, 'one brief comes back per job')
      assert.equal(job.prompt, `${LINE('rust-unsafe', join(root, 'xdg/opencode/skills/rust-unsafe/SKILL.md'))}\n\nRun Miri.`)
    })
  }))

test('the config directory is under HOME when XDG_CONFIG_HOME is unset', () =>
  withRoot(async root => {
    skill(root, 'project')
    skill(root, 'home/.config/opencode/skills/rust-architecture-review')
    await withEnv({ XDG_CONFIG_HOME: undefined, HOME: join(root, 'home') }, async () => {
      const [job] = await withRubrics(host(join(root, 'project')), [{ ...REVIEW, agent: 'rust-architecture-reviewer', prompt: 'Audit.' }])
      assert.ok(job, 'one brief comes back per job')
      assert.equal(job.prompt, `${LINE('rust-architecture-review', join(root, 'home/.config/opencode/skills/rust-architecture-review/SKILL.md'))}\n\nAudit.`)
    })
  }))

test("the project's file is named before the config directory's", () =>
  withRoot(async root => {
    skill(root, '.opencode/skills/rust-security')
    skill(root, 'xdg/opencode/skills/rust-security')
    await withEnv({ XDG_CONFIG_HOME: join(root, 'xdg') }, async () => {
      const [job] = await withRubrics(host(root), [{ ...REVIEW, agent: 'rust-security-scanner' }])
      assert.ok(job, 'one brief comes back per job')
      assert.equal(job.prompt, `${LINE('rust-security', join(root, '.opencode/skills/rust-security/SKILL.md'))}\n\nReview the diff.`)
    })
  }))

test('a login profile that prints before the answer does not turn its line into the file', () =>
  withRoot(async root => {
    skill(root, 'project')
    skill(root, 'home/.config/opencode/skills/rust-review')
    writeFileSync(join(root, 'home', '.bash_profile'), 'echo "welcome to the shell"\n')
    await withEnv({ XDG_CONFIG_HOME: undefined, HOME: join(root, 'home') }, async () => {
      assert.match(await host(join(root, 'project')).sh('echo answer'), /welcome to the shell/, 'the profile does print')
      const [job] = await withRubrics(host(join(root, 'project')), [REVIEW])
      assert.ok(job, 'one brief comes back per job')
      assert.equal(job.prompt, `${LINE('rust-review', join(root, 'home/.config/opencode/skills/rust-review/SKILL.md'))}\n\nReview the diff.`)
    })
  }))

test('a brief that gained no line is the job as written', () =>
  withRoot(async root => {
    skill(root, 'project')
    await withEnv({ XDG_CONFIG_HOME: join(root, 'none') }, async () => {
      const job = { ...REVIEW, agent: 'rust-security-scanner' }
      const [kept] = await withRubrics(host(join(root, 'project')), [job])
      assert.equal(kept, job, 'no file is behind the skill')
    })
  }))

test('an agent that is no lens keeps its brief, and nothing is asked of the shell', async () => {
  const { host: ctx, asked } = fakeHost()
  const task = { label: 'task', agent: 'review-task', prompt: 'Read.' }
  const tool = { label: 'deps', agent: '', prompt: 'Judge.' }
  assert.deepEqual(await withRubrics(ctx, [task, tool]), [task, tool])
  assert.deepEqual(asked, [])
})

test('each lens is sent to the skills its body names, and its brief follows them', async () => {
  const { host: ctx } = fakeHost(linked)
  /** @type {Job[]} */
  const jobs = [
    { label: 'review', agent: 'rust-reviewer', prompt: 'A' },
    { label: 'architecture', agent: 'rust-architecture-reviewer', prompt: 'B' },
    { label: 'security', agent: 'rust-security-scanner', prompt: 'C' },
    { label: 'miri', agent: 'rust-miri', prompt: 'D' },
  ]
  const briefs = await withRubrics(ctx, jobs)
  const file = (/** @type {string} */ name) => `/repo/.opencode/skills/${name}/SKILL.md`
  assert.deepEqual(
    briefs.map(b => b.prompt.split('\n\n')[0]),
    [
      `${LINE('rust-review', file('rust-review'))}\n${LINE('rust-testing', file('rust-testing'))}`,
      LINE('rust-architecture-review', file('rust-architecture-review')),
      LINE('rust-security', file('rust-security')),
      LINE('rust-unsafe', file('rust-unsafe')),
    ],
  )
  assert.deepEqual(
    briefs.map(b => b.prompt.split('\n\n')[1]),
    ['A', 'B', 'C', 'D'],
  )
})

test('a line the probe did not mark is not the file, before or after the marked one', async () => {
  const { host: ctx } = fakeHost(cmd => {
    // A profile's banner before the file; a line after it; a last line that merely ends like the path asked for.
    if (askedName(cmd) === 'rust-review') return 'last login: yesterday\n__craft_skill__ /links/rust-review/SKILL.md'
    if (askedName(cmd) === 'rust-testing') return '__craft_skill__ /links/rust-testing/SKILL.md\nbye'
    if (askedName(cmd) === 'rust-security') return 'no file at /links/rust-security/SKILL.md'
    return ''
  })
  const [review, security] = await withRubrics(ctx, [REVIEW, { ...REVIEW, agent: 'rust-security-scanner' }])
  assert.ok(review && security, 'one brief comes back per job')
  assert.equal(
    review.prompt,
    `${LINE('rust-review', '/links/rust-review/SKILL.md')}\n${LINE('rust-testing', '/links/rust-testing/SKILL.md')}\n\nReview the diff.`,
  )
  assert.equal(security.prompt, 'Review the diff.', 'no marked line: no file, so the brief is as written')
})

test('an agent with many jobs is asked once per skill, not once per job', async () => {
  const { host: ctx, asked } = fakeHost(linked)
  const jobs = ['a', 'b', 'c'].map(label => ({ ...REVIEW, label }))
  const briefs = await withRubrics(ctx, jobs)
  assert.equal(asked.length, 2, 'rust-review and rust-testing, each looked up once')
  assert.deepEqual(
    briefs.map(b => b.prompt),
    Array(3).fill(
      `${LINE('rust-review', '/repo/.opencode/skills/rust-review/SKILL.md')}\n${LINE('rust-testing', '/repo/.opencode/skills/rust-testing/SKILL.md')}\n\nReview the diff.`,
    ),
  )
})

/** The skills a text names as "`name` skill" — the form each lens agent's body and each brief line use. @param {string} text */
const namedSkills = text => [...new Set([...text.matchAll(/`([a-z0-9-]+)` skill/g)].map(m => m[1] ?? ''))].sort()

test('each lens is sent to the skills its agent file names — all of them, and no other', () =>
  withRoot(async root => {
    // Every skill craft ships is in the project: a brief names a skill only because the agent's file names it.
    for (const name of readdirSync(join(REPO, 'skills'))) skill(root, `.opencode/skills/${name}`)
    const dir = join(REPO, 'integrations/opencode/agents')
    const files = readdirSync(dir)
      .filter(file => file.endsWith('.md'))
      .map(file => ({ id: file.slice(0, -3), body: parseMarkdown(readFileSync(join(dir, file), 'utf8')).body }))
    await withEnv({ XDG_CONFIG_HOME: join(root, 'none') }, async () => {
      const briefs = await withRubrics(
        host(root),
        files.map(({ id }) => ({ ...REVIEW, agent: id })),
      )
      briefs.forEach((brief, i) => {
        const file = files[i]
        assert.ok(file, 'one brief per agent file')
        assert.deepEqual(namedSkills(brief.prompt), namedSkills(file.body), `${file.id}: sent to the skills its file names`)
      })
    })
  }))
