export const meta = {
  name: 'rust-audit',
  description: 'Retired: the Rust crate audit moved into craft:audit, the whole-project audit, which runs the Rust dimensions on a Rust project. This workflow runs nothing, files no record and answers where the audit went; it is dropped after one release.',
  whenToUse: 'Never — launch craft:audit instead (the audit skill says how). A launch made before the move gets one answer naming craft:audit and nothing runs.',
  phases: [{ title: 'Retired', detail: 'runs nothing: answers that craft:audit replaced it' }],
}
const CRAFT_VERSION = '0.65.0' // x-release-please-version
function rustAuditRetired(version){return["## Rust audit — retired","",`craft ${version} no longer ships \`craft:rust-audit\`; nothing ran, no record was filed. Launch \`craft:audit\` instead: the whole-project audit, which on a Rust project runs the Rust dimensions too (security, Miri, semver, build matrix, deps, unused crates, crate decomposition, test coverage, contracts). Its report is the verdict this workflow used to give.`,"","This stub is dropped after one release."].join(`
`)}async function __run(){return log("craft:rust-audit is retired: launch craft:audit"),rustAuditRetired(CRAFT_VERSION)}
return await __run();
//# sourceMappingURL=rust-audit.js.map
