// Installation-scoped rubric reads for the four shipped Rust lenses (realm @nick/craft, node #714).
import { lstatSync, realpathSync } from 'node:fs'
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
function hasAgentFile(dirs: string[], id: string, exceptTarget?: string): boolean {
  return dirs.some(dir =>
    ['agent', 'agents'].some(folder => {
      const file = join(dir, folder, `${id}.md`)
      if (!lstatSync(file, { throwIfNoEntry: false })) return false
      return exceptTarget === undefined || realpathSync(file) !== exceptTarget
    }),
  )
}

// Only the request hooks recognize install.sh's links. A config file always suppresses the package permission below.
export function hasConsumerAgentFile(directory: string, id: string, root = INSTALL_ROOT): boolean {
  const folder = RUST_LENSES.includes(id) ? '.installed-agents' : 'agents'
  return hasAgentFile(configDirs(directory), id, join(root, 'integrations', 'opencode', folder, `${id}.md`))
}

export function lensRules(directory: string, root: string): Map<string, string> {
  const rules = new Map<string, string>()
  const skills = join(root, 'skills').split(sep).join('/')
  // Both runtimes interpret resources as patterns. Never interpolate a pattern supplied by the install path.
  if (/[^a-zA-Z0-9 /_.:@'-]/.test(skills)) return rules
  const dirs = configDirs(directory)
  for (const id of RUST_LENSES) {
    try {
      if (!hasAgentFile(dirs, id)) rules.set(id, `${skills}/**`)
    } catch {
      // An unreadable config or dangling agent link is not proof of ownership.
    }
  }
  return rules
}
