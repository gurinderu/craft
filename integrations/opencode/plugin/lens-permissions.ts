// Installation-scoped rubric reads for the four shipped Rust lenses (realm @nick/craft, node #714), and the memory
// recall's reads of craft's own skills, its only reads outside the repository (#923).
import { createHash } from 'node:crypto'
import { closeSync, constants, fstatSync, lstatSync, openSync, readdirSync, readFileSync, readlinkSync, readSync, realpathSync } from 'node:fs'
import { homedir } from 'node:os'
import { dirname, join, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'

export const INSTALL_ROOT = resolve(dirname(realpathSync(fileURLToPath(import.meta.url))), '../../..')
export const RUST_LENSES = ['rust-architecture-reviewer', 'rust-miri', 'rust-reviewer', 'rust-security-scanner']

function installerDirs(directory: string): string[] {
  const dirs = [join(process.env['XDG_CONFIG_HOME'] || join(homedir(), '.config'), 'opencode')]
  for (let dir = resolve(directory); ; dir = dirname(dir)) {
    dirs.push(join(dir, '.opencode'))
    if (dirname(dir) === dir) return dirs
  }
}

function configDirs(directory: string): string[] {
  const extra = process.env['OPENCODE_CONFIG_DIR']
  return installerDirs(directory).concat(extra ? [resolve(extra)] : [])
}

const NONLITERAL = /[\\*?[\]{}()\p{Cc}\p{Zl}\p{Zp}]/u

// install.sh's render_lens, kept in shell there so installation does not require Node.
function renderedBytes(root: string, source: string): Buffer {
  const original = readFileSync(source)
  const skills = join(root, 'skills').split(sep).join('/')
  if (NONLITERAL.test(skills)) return original
  const end = original.indexOf('\n---\n')
  if (end < 0) throw new Error(`Missing frontmatter in ${source}`)
  const rule = Buffer.from(`permission:\n  external_directory:\n    '${skills.replaceAll("'", "''")}/**': allow\n`)
  // awk prints each input line with a terminating newline.
  const suffix = original.at(-1) === 10 ? Buffer.alloc(0) : Buffer.from('\n')
  return Buffer.concat([original.subarray(0, end + 1), rule, original.subarray(end + 1), suffix])
}

function matchesRender(path: string, expected: Buffer): boolean {
  const fd = openSync(path, constants.O_RDONLY | constants.O_NOFOLLOW | constants.O_NONBLOCK)
  try {
    const stat = fstatSync(fd)
    if (!stat.isFile() || stat.size !== expected.length) return false
    // Read at most one byte past the expected render, even if the opened file grows.
    const actual = Buffer.alloc(expected.length + 1)
    return readSync(fd, actual) === expected.length && actual.subarray(0, expected.length).equals(expected)
  } finally {
    closeSync(fd)
  }
}

function installerLens(dir: string, folder: string, file: string, id: string, root: string, source: string): boolean {
  if (folder !== 'agents' || !lstatSync(dir).isDirectory() || !lstatSync(join(dir, folder)).isDirectory()) return false
  const expected = renderedBytes(root, source)
  const stem = `.craft-rendered-${id}-${createHash('sha256').update(expected).digest('hex')}`
  const target = readlinkSync(file)
  const suffix = target.slice(`../${stem}`.length)
  if (target !== `../${stem}${suffix}` || !/^(-m[0246][04][04])?\.md$/u.test(suffix)) return false
  return matchesRender(join(dir, `${stem}${suffix}`), expected)
}

// Only the hooks recognize install.sh's registrations. Package permissions below skip *all* config files.
export function hasConsumerAgentFile(directory: string, id: string, root = INSTALL_ROOT): boolean {
  const source = join(root, 'integrations', 'opencode', 'agents', `${id}.md`)
  const destinations = new Set(installerDirs(directory))
  return configDirs(directory).some(dir =>
    ['agent', 'agents'].some(folder => {
      const file = join(dir, folder, `${id}.md`)
      const stat = lstatSync(file, { throwIfNoEntry: false })
      if (!stat) return false
      if (!stat.isSymbolicLink()) return true
      if (!RUST_LENSES.includes(id)) return realpathSync(file) !== source
      return !destinations.has(dir) || !installerLens(dir, folder, file, id, root, source)
    }),
  )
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
  if (NONLITERAL.test(skills)) return rules
  const candidates = new Set([...RUST_LENSES, 'memory-recall'])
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
