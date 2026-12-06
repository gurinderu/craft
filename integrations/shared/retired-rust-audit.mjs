// The released `craft:rust-audit` workflow and the OpenCode `/rust-audit` command, retired into `craft:audit` and
// `/audit`, the whole-project audit, which runs the Rust dimensions on a Rust project (realm @nick/craft, node #150).
// Kept for one release so a launch written before the move learns where the audit went; dropped after it.

/** What a launch of the retired workflow answers: it ran nothing, and where the audit went. @param {string} version @returns {string} */
export function rustAuditRetired(version) {
  return [
    '## Rust audit — retired',
    '',
    `craft ${version} no longer ships \`craft:rust-audit\`; nothing ran, no record was filed. Launch \`craft:audit\` instead: the whole-project audit, which on a Rust project runs the Rust dimensions too (security, Miri, semver, build matrix, deps, unused crates, crate decomposition, test coverage, contracts). Its report is the verdict this workflow used to give.`,
    '',
    'This stub is dropped after one release.',
  ].join('\n')
}
