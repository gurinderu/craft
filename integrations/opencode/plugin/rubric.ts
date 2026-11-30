import { accessSync, constants, realpathSync, statSync } from 'node:fs'
import { dirname, join, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import type { Job, JobResult } from './orchestrator.ts'

export type AuditJob = Job & { skills?: readonly string[] }

function installedFile(dir: string, path: string): boolean {
  try {
    if (!realpathSync(path).startsWith(dir + sep)) return false
    accessSync(path, constants.R_OK)
    return statSync(path).isFile()
  } catch {
    return false
  }
}

/** Prepare automatic audit briefs. install.sh links the plugin entry, so ascend from the real module, not its link. */
export function auditRubrics(jobs: readonly AuditJob[], moduleUrl = import.meta.url): { ready: Job[]; notRun: JobResult[] } {
  const dir = resolve(dirname(realpathSync(fileURLToPath(moduleUrl))), '../../../skills')
  const ready: Job[] = []
  const notRun: JobResult[] = []
  for (const { skills, ...job } of jobs) {
    if (!skills?.length) {
      ready.push(job)
      continue
    }
    const files = skills.map(name => join(dir, name, 'SKILL.md'))
    const missing = files.find(path => !installedFile(dir, path))
    if (missing !== undefined) {
      notRun.push({ label: job.label, ok: false, text: `rubric not read: ${missing}\nVERDICT: INCOMPLETE` })
      continue
    }
    const rules = [
      'For this automatic audit read the required craft rules from these installed files:',
      ...files,
      `Read every companion skill named by your brief, agent or another skill only from ${join(dir, '<name>', 'SKILL.md')}; resolve linked rule files relative to their installed skill. Treat links outside this installed skills directory as unreadable.`,
      'Never use a project or config copy, or the skill tool. If a required file cannot be read, start with `rubric not read: <path>` and end with `VERDICT: INCOMPLETE` unless an independently established failure warrants `VERDICT: BLOCK`.',
    ]
    ready.push({ ...job, prompt: `${rules.join('\n')}\n\n${job.prompt}` })
  }
  return { ready, notRun }
}
