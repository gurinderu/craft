// Installation-scoped rubric reads for the four shipped Rust lenses (realm @nick/craft, node #714).
import { lstatSync, readdirSync, realpathSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

export const INSTALL_ROOT = resolve(dirname(realpathSync(fileURLToPath(import.meta.url))), '../../..')
export const RUST_LENSES = ['rust-architecture-reviewer', 'rust-miri', 'rust-reviewer', 'rust-security-scanner']

function configDirs(directory: string): string[] {
  const dirs = [join(process.env['XDG_CONFIG_HOME'] || join(homedir(), '.config'), 'opencode')]
  if (process.env['OPENCODE_CONFIG_DIR']) dirs.push(process.env['OPENCODE_CONFIG_DIR'])
  for (let dir = resolve(directory); ; dir = dirname(dir)) {
    dirs.push(join(dir, '.opencode'))
    if (dirname(dir) === dir) return dirs
  }
}

// 2.2.7 applies config-folder agents *after* the editor. An absent draft says nothing about a user's override.
function hasAgentFile(dirs: string[], id: string, exceptTarget: string): boolean {
  return dirs.some(dir =>
    ['agent', 'agents'].some(folder => {
      const file = join(dir, folder, `${id}.md`)
      if (!lstatSync(file, { throwIfNoEntry: false })) return false
      return realpathSync(file) !== exceptTarget
    }),
  )
}

// Only the request hooks recognize install.sh's links. A config file always suppresses the package permission below.
export function hasConsumerAgentFile(directory: string, id: string, root = INSTALL_ROOT): boolean {
  const folder = RUST_LENSES.includes(id) ? '.installed-agents' : 'agents'
  return hasAgentFile(configDirs(directory), id, join(root, 'integrations', 'opencode', folder, `${id}.md`))
}

function agentFiles(folder: string): string[] {
  try {
    return readdirSync(folder)
  } catch (error) {
    if ((error as NodeJS.ErrnoException).code === 'ENOENT') return []
    throw error
  }
}

export function lensRules(directory: string, root: string): Map<string, string> {
  const rules = new Map<string, string>()
  const skills = join(root, 'skills').split(sep).join('/')
  // Both runtimes interpret resources as patterns. Never interpolate a pattern supplied by the install path.
  if (/[\\*?[\]{}()\p{Cc}\p{Zl}\p{Zp}]/u.test(skills)) return rules
  const candidates = new Set(RUST_LENSES)
  try {
    for (const dir of new Set(configDirs(directory))) {
      for (const folder of ['agent', 'agents']) {
        for (const file of agentFiles(join(dir, folder))) {
          if (file.endsWith('.md')) candidates.delete(file.slice(0, -3))
        }
      }
    }
  } catch {
    return rules // An unreadable directory could override any lens.
  }
  for (const id of candidates) rules.set(id, `${skills}/**`)
  return rules
}
