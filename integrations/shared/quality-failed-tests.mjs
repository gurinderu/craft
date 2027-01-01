// The failed tests of one checkout, for the quality delta (realm @nick/craft, #147, #1120): read from
// Vitest's JSON report, and listed under the summary's table for each side that has any. Names and
// messages are text of the measured checkout: each becomes one plain line, shown in a code block.
import fs from 'node:fs'
import { stripVTControlCharacters } from 'node:util'
import { asRecord } from './quality-readers.mjs'

/** @template T @typedef {import('./quality-result.mjs').Result<T>} Result */
/** One failed test; `name` is null for a file that failed outside its tests, `error` the one or two lines kept. @typedef {{ file: string, name: string | null, error: string }} FailedTest */

/** Failed tests listed per side, and the characters kept of each line. */
const MAX_TESTS = 20
const MAX_LINE = 200

/** A tool's own error: in a line that says it, and at the very start of one (an indented `error:` is a printed object's field). */
const SAYS_ERROR = /(?:^|\s)(?:error[:[]|fatal:)/
const ERROR_LINE = /^(?:error[:[]|fatal:)/

/** @param {unknown} x @returns {Record<string, unknown>[]} */
const records = x => (Array.isArray(x) ? /** @type {unknown[]} */ (x).map(asRecord).filter(r => r != null) : [])

/** What matches the checkout's own path, as given or as resolved, bare or in a file: URL. @param {string} root */
function rootPattern(root) {
  const roots = [fs.realpathSync(root), root].map(r => r.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'))
  // False positive: both roots are escaped above and match literally, and they are the measured checkout's own path.
  // nosemgrep: javascript.lang.security.audit.detect-non-literal-regexp.detect-non-literal-regexp
  return new RegExp(`(?<![\\w.-])(?:file://)?(?:${roots.join('|')})(?:(/)|(?![\\w.-]))`, 'g')
}

/**
 * Vitest's JSON report → its failed tests, by file. A file that failed outside its tests is listed too: one
 * that did not load (the report gives it no test, and the error as the file's `message`), or one whose
 * hook broke (at file level the error is the `message`; inside a describe beforeAll's is not in the report:
 * the message is empty, the tests skipped).
 * @param {unknown} report @param {string} root the checkout measured, whose path is cut from the text @returns {FailedTest[]}
 */
export function failedTestsFromVitest(report, root) {
  const here = rootPattern(root)
  /** @param {unknown} x */
  const lines = x =>
    stripVTControlCharacters(typeof x === 'string' ? x : '')
      .replace(here, (_, /** @type {string | undefined} */ slash) => (slash ? '' : '.'))
      .split(/[\n\p{Zl}\p{Zp}]+/u)
      .map(l => l.replace(/\p{Cc}+/gu, ' ').trimEnd())
      .filter(Boolean)
  /** @param {unknown} x */
  const plain = x =>
    lines(x)
      .map(l => l.trim())
      .join(' ')
  /** The first line; when it does not say the error (a tool's progress), the first later line that does, too. @param {unknown} x */
  const errorOf = x => {
    const [first = 'no message in the report', ...rest] = lines(x)
    const said = SAYS_ERROR.test(first) ? undefined : rest.find(l => ERROR_LINE.test(l))
    return said ? `${first.trim()}\n${said}` : first.trim()
  }
  return records(asRecord(report)?.['testResults'])
    .flatMap(f => {
      const file = plain(f['name'])
      const failed = records(f['assertionResults']).filter(t => t['status'] === 'failed')
      const tests = failed.map(t => {
        const messages = t['failureMessages']
        return { file, name: plain(t['fullName']), error: errorOf(Array.isArray(messages) ? messages[0] : null) }
      })
      const outside = f['status'] === 'failed' && (!tests.length || f['message'])
      return outside ? [{ file, name: null, error: errorOf(f['message']) }, ...tests] : tests
    })
    .sort((a, b) => a.file.localeCompare(b.file))
}

/** @param {string} s */
const cut = s => (s.length > MAX_LINE ? `${s.slice(0, MAX_LINE).replace(/[\uD800-\uDBFF]$/, '')}…` : s)

/**
 * The block of one side's failed tests; nothing when it has none. No line can close the fence: each
 * carries a mark of its own ("›", "↳") beside the checkout's text.
 * @param {string} side @param {Result<{ failures: FailedTest[] }>} tests @returns {string[]}
 */
export function failedTestsSection(side, tests) {
  const all = tests.status === 'ok' ? tests.value.failures : []
  if (!all.length) return []
  const left = all.length - MAX_TESTS
  return [
    '',
    `**Failed tests on ${side}** (the first line of each error, and its \`error:\` line)`,
    '',
    '```text',
    ...all
      .slice(0, MAX_TESTS)
      .flatMap(t => [`› ${cut(`${t.file} › ${t.name ?? '(the file itself, outside its tests)'}`)}`, ...t.error.split('\n').map(l => `  ↳ ${cut(l)}`)]),
    ...(left > 0 ? [`… and ${left} more`] : []),
    '```',
  ]
}
