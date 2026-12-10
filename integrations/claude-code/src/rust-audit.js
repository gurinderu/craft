import { rustAuditRetired } from '../../shared/retired-rust-audit.mjs'

export const meta = {
  name: 'rust-audit',
  description: 'Retired: the Rust crate audit moved into craft:audit, the whole-project audit, which runs the Rust dimensions on a Rust project. This workflow runs nothing, files no record and answers where the audit went; it is dropped after one release.',
  whenToUse: 'Never — launch craft:audit instead (the audit skill says how). A launch made before the move gets one answer naming craft:audit and nothing runs.',
  phases: [{ title: 'Retired', detail: 'runs nothing: answers that craft:audit replaced it' }],
}

export async function __run() {
// The craft release this engine shipped in, held to the plugin manifest by `cargo xtask check-workflows`.
const CRAFT_VERSION = '0.64.0' // x-release-please-version
log('craft:rust-audit is retired: launch craft:audit')
return rustAuditRetired(CRAFT_VERSION)
}
