// An agent file's pattern as OpenCode reads a tool name or a path against it: `*` any run of characters, every other
// character itself. Matched without building a regular expression from the pattern (realm @nick/craft, node #923).

/** Whether `name` matches `pattern`, `*` standing for any run of characters, the rest literal. */
export function wildcard(pattern: string, name: string): boolean {
  const parts = pattern.split('*')
  const first = parts[0] ?? ''
  if (parts.length === 1) return name === first
  const last = parts.at(-1) ?? ''
  const end = name.length - last.length
  if (end < first.length || !name.startsWith(first) || !name.endsWith(last)) return false
  let at = first.length
  for (const part of parts.slice(1, -1)) {
    const found = name.indexOf(part, at)
    if (found < 0 || found + part.length > end) return false
    at = found + part.length
  }
  return true
}
