// What a Claude Code driver returns, as a terminal may show it: every control character (Unicode's Cc — ESC, a line
// break, a carriage return, DEL, the C1 controls) and every invisible format character spelled as `\uXXXX` of its UTF-16
// units, the driver's own line breaks kept. The binary's step JSON decodes back to whatever bytes the reviewed
// repository put in a path or a ref, and the driver builds its answer from those fields, so the answer is spelled once
// where it is returned. It mirrors `visible_lines` of the binary's cleaner (cli/crates/craft-store/src/plain/visible.rs),
// the same characters spelled the same way (realm @nick/craft, node #884).

/** The characters spelled: Cc, and the format characters the binary's `invisible` names. */
const HIDDEN = /[\p{Cc}\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069\u200b\u180e\u2060-\u2064\u206a-\u206f\ufeff\ufff9-\ufffb\u{e0000}-\u{e007f}]/gu

/** `c` as JSON's `\uXXXX` of each of its UTF-16 units. @param {string} c @returns {string} */
const spell = c => Array.from({ length: c.length }, (_, i) => `\\u${c.charCodeAt(i).toString(16).padStart(4, '0')}`).join('')

/** `text` as one line that hides nothing and drops nothing. @param {string} text @returns {string} */
export const visible = text => text.replace(HIDDEN, spell)

/** `text` line by line as {@link visible} shows each, its line breaks kept. @param {string} text @returns {string} */
export const visibleLines = text => text.split('\n').map(visible).join('\n')

/**
 * `text` with every line after its first indented by four spaces: a line of what a host or a note said passes for none
 * of the answer's own — a `## Verdict`, a finding's `- ` row —, whether read as text or as Markdown, where four
 * spaces after a paragraph's line continue it rather than start a heading or a list item.
 * @param {string} text @returns {string}
 */
export const indented = text => text.split('\n').join('\n    ')
