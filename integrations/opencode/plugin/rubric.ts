import { constants } from 'node:fs'
import { access, realpath, stat } from 'node:fs/promises'
import { dirname, join, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import type { Job, JobResult } from './orchestrator.ts'

export type AuditJob = Job & { skills?: readonly string[] }

/** The file-system calls a rubric lookup makes: a seam, so a test can hold one of them. */
export interface RubricReader {
  realpath(path: string): Promise<string>
  access(path: string, mode: number): Promise<void>
  stat(path: string): Promise<{ isFile(): boolean }>
}

const FS: RubricReader = { realpath: p => realpath(p), access: (p, mode) => access(p, mode), stat: p => stat(p) }

/**
 * How long one check waits for its rubric lookup before it is reported not run: a lookup on a stalled mount never
 * answers, and the audit would wait for it forever. Other checks do not wait for it at all.
 */
export const RUBRIC_READ_MS = 30_000

async function installedFile(reader: RubricReader, dir: string, path: string): Promise<boolean> {
  try {
    if (!(await reader.realpath(path)).startsWith(dir + sep)) return false
    await reader.access(path, constants.R_OK)
    return (await reader.stat(path)).isFile()
  } catch {
    return false
  }
}

function notRun(label: string, why: string): JobResult {
  return { label, ok: false, text: `rubric not read: ${why}\nVERDICT: INCOMPLETE` }
}

function brief(job: Job, dir: string, files: readonly string[]): Job {
  const rules = [
    'For this automatic audit read the required craft rules from these installed files:',
    ...files,
    `Read every companion skill named by your brief, agent or another skill only from ${join(dir, '<name>', 'SKILL.md')}; resolve linked rule files relative to their installed skill. Treat links outside this installed skills directory as unreadable.`,
    'Never use a project or config copy, or the skill tool. If a required file cannot be read, start with `rubric not read: <path>` and end with `VERDICT: INCOMPLETE` unless an independently established failure warrants `VERDICT: BLOCK`.',
  ]
  return { ...job, prompt: `${rules.join('\n')}\n\n${job.prompt}` }
}

/** install.sh links the plugin entry, so ascend from the real module, not its link. `pending` names what is unanswered. */
async function lookUp(job: Job, skills: readonly string[], moduleUrl: string, reader: RubricReader, pending: { path: string }): Promise<Job | JobResult> {
  pending.path = fileURLToPath(moduleUrl)
  const dir = resolve(dirname(await reader.realpath(pending.path)), '../../../skills')
  const files = skills.map(name => join(dir, name, 'SKILL.md'))
  const checks = files.map(path => ({ path, ok: installedFile(reader, dir, path) }))
  for (const { path, ok } of checks) {
    pending.path = path
    if (!(await ok)) return notRun(job.label, path)
  }
  return brief(job, dir, files)
}

/**
 * Prepare one automatic audit brief. A check that needs no rubric is ready at once; one that does waits for its own
 * lookup alone, and a lookup that fails or does not answer within `deadlineMs` reports that check not run — no
 * other check waits for it. Never rejects.
 */
export function auditRubric(job: AuditJob, moduleUrl = import.meta.url, reader: RubricReader = FS, deadlineMs = RUBRIC_READ_MS): Promise<Job | JobResult> {
  const { skills, ...rest } = job
  if (!skills?.length) return Promise.resolve(rest)
  const pending = { path: '' }
  let timer: ReturnType<typeof setTimeout> | undefined
  const late = new Promise<JobResult>(r => {
    timer = setTimeout(() => r(notRun(rest.label, `${pending.path} (no answer within ${String(deadlineMs)} ms)`)), deadlineMs)
  })
  const looked = lookUp(rest, skills, moduleUrl, reader, pending).catch((e: unknown) =>
    notRun(rest.label, `${pending.path} (${e instanceof Error ? e.message : String(e)})`),
  )
  return Promise.race([looked, late]).finally(() => {
    clearTimeout(timer)
  })
}
