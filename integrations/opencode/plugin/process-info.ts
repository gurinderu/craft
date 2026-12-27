// What the plugin asks of a process by its pid: the words it was started with and when it started, read from /proc
// where there is one, else from `ps`, asked in one zone and one language whoever asks. Nothing here throws: a process that cannot be read has no words and no start.
import { execFile } from 'node:child_process'
import { readFile } from 'node:fs/promises'

const ps = (field: string, pid: number) =>
  new Promise<string>(resolve => {
    execFile('ps', ['-o', `${field}=`, '-p', String(pid)], { timeout: 5000, env: { ...process.env, TZ: 'UTC', LC_ALL: 'C' } }, (error, stdout) => {
      resolve(error ? '' : stdout.trim())
    })
  })

/** The words the process was started with, [] when unread. */
export async function wordsOf(pid: number): Promise<string[]> {
  try {
    return (await readFile(`/proc/${String(pid)}/cmdline`, 'utf8')).split('\0').filter(Boolean)
  } catch {
    return (await ps('args', pid)).split(/\s+/).filter(Boolean)
  }
}

/**
 * When the process started, in the host's own form, the same to every process that asks, so a reused pid is told from it;
 * '' when it cannot be read or there is none.
 */
export async function startOf(pid: number, proc = '/proc'): Promise<string> {
  try {
    // Field 22 of /proc/<pid>/stat, counted after the command's closing parenthesis: the command may hold spaces.
    const stat = await readFile(`${proc}/${String(pid)}/stat`, 'utf8')
    return stat.slice(stat.lastIndexOf(')') + 2).split(' ')[19] ?? ''
  } catch {
    return ps('lstart', pid)
  }
}

/**
 * Whether this server belongs to an `opencode run --standalone`: such a run starts a private `serve --stdio` and ends it
 * with its turn, a run still going killed with it (observed on 2.6.6, realm @nick/craft, node #1092). A run against the
 * background service cannot be told from any other client's session.
 */
export async function endsWithItsTurn(argv: readonly string[] = process.argv, parent: () => Promise<string[]> = () => wordsOf(process.ppid)): Promise<boolean> {
  return argv.includes('--stdio') && (await parent()).slice(1).includes('run')
}
