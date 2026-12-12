// The YAML frontmatter of craft's own Markdown files (agents, commands, skills), as far as they spell it: `key: value`
// scalars (quotes stripped, true/false read as booleans), folded (`>`, `>-`) and literal (`|`, `|-`) block scalars, and
// one level of nested `key:` map, its keys quotable. Not a YAML parser: the plugin ships no dependency for one, and
// these files are ours (plugin-content.test.mjs reads every shipped file through it).

export type Scalar = string | boolean
export type Nested = Record<string, Scalar | Record<string, Scalar>>
export type FrontValue = Scalar | Nested
export interface Markdown {
  data: Record<string, FrontValue>
  body: string
}

function scalar(raw: string): Scalar {
  const v = raw.trim()
  if (v === 'true' || v === 'false') return v === 'true'
  const quoted = /^(['"])(.*)\1$/.exec(v)
  return quoted ? (quoted[2] ?? '') : v
}

const indented = (line: string) => line === '' || /^\s/.test(line)

// The block scalar's lines (the indented ones after its key), folded into one line per paragraph or kept as they are.
function block(lines: string[], style: string): string {
  const text = lines.map(l => l.trim())
  if (style.startsWith('|')) return text.join('\n').trimEnd()
  return text
    .join('\n')
    .split(/\n{2,}/)
    .map(p => p.split('\n').join(' ').trim())
    .join('\n')
    .trim()
}

const NESTED_KEY = /^(\s+)(['"]?)([\w.*-]+)\2:\s*(.*)$/

/** One indented `key: value` line: its indent, key and value, or undefined when it is not one. */
function entry(line: string): { indent: number; key: string; rest: string } | undefined {
  const m = NESTED_KEY.exec(line)
  if (m?.[1] === undefined || m[3] === undefined) return undefined
  return { indent: m[1].length, key: m[3], rest: (m[4] ?? '').trim() }
}

function nested(lines: string[]): Nested {
  const out: Nested = {}
  // A quoted key is a key (`"*_*"`: bare, YAML would read an alias); a line dropped here would leave an agent
  // without the rule it spells (realm @nick/craft, node #694). A key with nothing after its colon holds the
  // more indented keys below it, one level more (a permission's patterns, node #923).
  let under: Record<string, Scalar> | undefined
  let depth = -1
  for (const e of lines.map(entry)) {
    if (e === undefined) continue
    if (under !== undefined && e.indent > depth) {
      under[e.key] = scalar(e.rest)
      continue
    }
    depth = e.indent
    under = e.rest === '' ? {} : undefined
    out[e.key] = under ?? scalar(e.rest)
  }
  return out
}

// One key's value: a block scalar, a nested map (nothing after the colon) or a plain scalar.
function value(rest: string, under: string[]): FrontValue {
  if (/^[>|]-?$/.test(rest)) return block(under, rest)
  return rest === '' ? nested(under) : scalar(rest)
}

function fields(lines: string[]): Record<string, FrontValue> {
  const data: Record<string, FrontValue> = {}
  for (let i = 0; i < lines.length; i++) {
    const m = /^([\w-]+):\s*(.*)$/.exec(lines[i] ?? '')
    if (m?.[1] === undefined) continue
    let end = i + 1
    while (end < lines.length && indented(lines[end] ?? '')) end++
    data[m[1]] = value((m[2] ?? '').trim(), lines.slice(i + 1, end))
    i = end - 1
  }
  return data
}

/** `text`'s frontmatter and the body after it; a text without frontmatter is all body. */
export function parseMarkdown(text: string): Markdown {
  const lines = text.replace(/\r\n/g, '\n').split('\n')
  const close = lines[0] === '---' ? lines.indexOf('---', 1) : -1
  if (close < 0) return { data: {}, body: text.trim() }
  return {
    data: fields(lines.slice(1, close)),
    body: lines
      .slice(close + 1)
      .join('\n')
      .trim(),
  }
}
