// The rubric files of the four Rust lens agents, for the briefs the plugin writes them itself on OpenCode 1.x.
//
// A lens agent has no `skill` tool: it reads its rubric from the file its brief names, else from
// `.opencode/skills/<name>/SKILL.md` in the project (each agent's body). Left open, that tool is offered to a lens
// and, under `install.sh --global`, serves it the skill from the config directory; closed by the agent's file, the
// lens has the file alone. `install.sh` links craft's skills into the project under `--project` and into the config
// directory under `--global`, so under `--global` the project holds none of them, and a brief that named no file sent
// its lens to a path with nothing behind it — and a lens held to `rubric not read` judges by nothing, so four
// dimensions of the audit and every validation were not run. A task message of the review's binary ends with the
// file's path (cli/bin/craft/src/run/task.rs, `skill_line`); these briefs begin with the paths of the skills each
// agent names (realm @nick/craft, node #714). On 2.x nothing comes here: both tools answer before any child session
// (tools.ts).
import type { Workspace } from './host.ts'
import type { Job } from './orchestrator.ts'

// Each lens agent's body names its skills: its rubric, then those it sends the agent to for a part of the work.
const LENS_SKILLS: ReadonlyMap<string, readonly string[]> = new Map([
  ['rust-reviewer', ['rust-review', 'rust-testing']],
  ['rust-architecture-reviewer', ['rust-architecture-review']],
  ['rust-security-scanner', ['rust-security']],
  ['rust-miri', ['rust-unsafe']],
])

// The two directories `install.sh` links craft's skills into, as it spells them: the project's, then the config's.
const SKILL_DIRS = '"$PWD/.opencode/skills" "${XDG_CONFIG_HOME:-$HOME/.config}/opencode/skills"'

// What the probe prints before the file it found, so that only its own line is read as the file.
const MARKER = '__craft_skill__'
// Built from it, not written as a literal: a regular-expression literal interpolates nothing.
const MARKED_LINE = new RegExp(`^${MARKER} (.+)$`, 'm')

/**
 * The file of skill `name` as OpenCode loads it — the project's before the config directory's — or "" where neither
 * holds it. The probe marks the line it prints: a login shell's profile may print lines of its own, before or after.
 */
async function skillFile(ctx: Workspace, name: string): Promise<string> {
  const file = `$d/${name}/SKILL.md`
  const probe = await ctx.sh(`for d in ${SKILL_DIRS}; do [ -f "${file}" ] && { printf '${MARKER} %s\\n' "${file}"; break; }; done; true`)
  return probe.match(MARKED_LINE)?.[1] ?? ''
}

/**
 * The lines that send `agent` to the files of its skills, one per skill found; "" for an agent that is no lens, or
 * when no file is behind its skills — then the brief names none, and the agent's own body holds it to `rubric not read`.
 */
async function rubricLines(ctx: Workspace, agent: string): Promise<string> {
  const names = LENS_SKILLS.get(agent)
  if (names === undefined) return ''
  const files = await Promise.all(names.map(async name => [name, await skillFile(ctx, name)] as const))
  return files
    .filter(([, file]) => file !== '')
    .map(([name, file]) => `The \`${name}\` skill is the file ${file}: read it from there.`)
    .join('\n')
}

/**
 * `jobs` with each lens agent's brief preceded by the lines naming its rubric files; a brief that gained none is the
 * same job. One lookup per agent, whatever the number of its jobs.
 */
export async function withRubrics(ctx: Workspace, jobs: readonly Job[]): Promise<Job[]> {
  const lines = new Map<string, Promise<string>>()
  return Promise.all(
    jobs.map(async j => {
      const rubric = lines.get(j.agent) ?? rubricLines(ctx, j.agent)
      lines.set(j.agent, rubric)
      const found = await rubric
      return found === '' ? j : { ...j, prompt: `${found}\n\n${j.prompt}` }
    }),
  )
}
