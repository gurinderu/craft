//! The prose docs and manifests the decoupling from other plugins covers.

use std::path::Path;

use super::Report;
use super::refs::{FOREIGN, foreign_dependencies};
use super::scan::Scan;

/// Prose docs the decoupling touched; not integrations/shared/, whose tests carry the foreign prefix on purpose, nor
/// docs/, a historical design archive.
const DOCS: [&str; 5] = [
    "README.md",
    "MAP.md",
    "CLAUDE.md",
    "integrations/opencode/README.md",
    "integrations/opencode/install.sh",
];
/// Manifests that must not declare a dependency on a foreign plugin.
const MANIFESTS: [&str; 2] = [
    "integrations/claude-code/.claude-plugin/plugin.json",
    ".claude-plugin/marketplace.json",
];

/// Each doc's foreign references and each manifest's foreign dependencies.
pub fn check(scan: &Scan<'_>, report: &mut Report) {
    for rel in DOCS.into_iter().filter(|r| scan.root.join(r).exists()) {
        if let Some(src) = scan.read(Path::new(rel), rel, report) {
            report.fail(rel, scan.foreign(&src));
        }
    }
    for rel in MANIFESTS.into_iter().filter(|r| scan.root.join(r).exists()) {
        let Some(src) = scan.read(Path::new(rel), rel, report) else {
            continue;
        };
        match serde_json::from_str(&src) {
            Ok(manifest) => report.fail(
                rel,
                foreign_dependencies(&manifest, &FOREIGN)
                    .into_iter()
                    .map(|d| format!("forbidden dependency {d} (craft is self-contained)")),
            ),
            Err(e) => report.fail(rel, [format!("not JSON: {e}")]),
        }
    }
}
