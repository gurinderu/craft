// A position in a built engine read back to its source through the map beside it, for the gate's own messages:
// integrations/shared/built-sandbox-names.mjs names a refused name's source place this way. The reader a consumer runs
// is the craft binary's `craft engine-map` (cli/crates/craft-engine-map; realm @nick/craft, #562 B12), whose
// tests (cli/crates/craft-engine-map/src/tests.rs) hold it to this one over every shipped map. Node's standard library only.
import fs from 'node:fs'
import path from 'node:path'
import { parseJson } from './json-object.mjs'

/** Where the engines ship under `root`, relative to it: workflows/ in an installed copy, the delivery's in a checkout. */
const CHECKOUT_WORKFLOWS = path.join('integrations', 'claude-code', 'workflows')
/** @param {string} root @returns {string} */
const workflowsDir = root => (fs.existsSync(path.join(root, 'workflows')) ? 'workflows' : CHECKOUT_WORKFLOWS)
const B64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
/** The engine's file name: `review`, `craft:review` and `review.js` are one. @param {string} engine */
const engineName = engine => engine.replace(/^craft:/, '').replace(/\.js$/, '')

/** @typedef {{ sources: string[], mappings: string, sourceRoot?: string }} SourceMap */
/** @typedef {[number, number, number, number]} Segment  generated column, source index, source line, source column — 0-based */

/**
 * The Base64 VLQ numbers of one segment.
 * @param {string} seg @returns {number[]}
 */
function decodeVlq(seg) {
  /** @type {number[]} */
  const out = []
  let value = 0
  let shift = 0
  for (const ch of seg) {
    const digit = B64.indexOf(ch)
    if (digit < 0) throw new Error(`not a Base64 VLQ digit: '${ch}'`)
    value += (digit & 31) << shift
    if (digit & 32) {
      shift += 5
      continue
    }
    out.push(value & 1 ? -(value >>> 1) : value >>> 1)
    value = 0
    shift = 0
  }
  if (shift) throw new Error(`a VLQ number runs past the end of segment '${seg}'`)
  return out
}

/**
 * Every mapped segment, per generated line, in absolute positions; segments without a source are left out.
 * @param {string} mappings @returns {Segment[][]}
 */
function decodeMappings(mappings) {
  let src = 0
  let line = 0
  let col = 0
  return mappings.split(';').map(text => {
    let gen = 0
    /** @type {Segment[]} */
    const segs = []
    for (const seg of text.split(',')) {
      if (!seg) continue
      const [g = 0, s, l, c] = decodeVlq(seg)
      gen += g
      if (s === undefined || l === undefined || c === undefined) continue
      src += s
      line += l
      col += c
      segs.push([gen, src, line, col])
    }
    return segs
  })
}

/**
 * Where a 1-based line and column of the generated file was written: the last segment at or before it on its line.
 * @param {SourceMap} map @param {number} line @param {number} column
 * @returns {{ source: string, line: number, column: number } | null}  1-based; null where nothing is mapped
 */
function originalPosition(map, line, column) {
  const segs = decodeMappings(map.mappings)[line - 1] ?? []
  const at = segs.filter(s => s[0] <= column - 1).pop()
  const source = at && map.sources[at[1]]
  return at && source !== undefined ? { source, line: at[2] + 1, column: at[3] + 1 } : null
}

/**
 * A position of workflows/<engine>.js as a repo-relative place in integrations/claude-code/src/ or integrations/shared/, with that line's text when readable.
 * @param {string} root @param {string} engine  `review`, `craft:review` or `review.js`
 * @param {number} line @param {number} column
 * @returns {{ file: string, line: number, column: number, text: string | null }}  throws when there is no map or no mapping
 */
export function locate(root, engine, line, column) {
  const name = engineName(engine)
  const dir = workflowsDir(root)
  const mapFile = path.join(root, dir, `${name}.js.map`)
  if (!fs.existsSync(mapFile))
    throw new Error(`${dir}/${name}.js.map is absent — ${dir}/${name}.js is not bundled (or no such engine): read the position in that file itself`)
  /** @type {SourceMap} */
  const map = parseJson(fs.readFileSync(mapFile, 'utf8'))
  const at = originalPosition(map, line, column)
  if (!at)
    throw new Error(`${dir}/${name}.js:${line}:${column} maps to no source — the banner (meta, the version stamp) and the closing call of __run are not mapped`)
  // A map's sources are relative to workflows/ in the installed layout, where the build places its outfile
  // (integrations/shared/engine-bundle.mjs), so the source's place under `root` is the same in an installed copy and in a checkout.
  const file = path.posix.normalize(path.posix.join('workflows', map.sourceRoot ?? '', at.source))
  const abs = path.join(root, file)
  const text = fs.existsSync(abs) ? (fs.readFileSync(abs, 'utf8').split('\n')[at.line - 1] ?? null) : null
  return { file, line: at.line, column: at.column, text }
}
