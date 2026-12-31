//! The prose docs and manifests the decoupling from other plugins covers, and the docs and data read for their
//! references under craft's prefixes and its plugins in install commands alone (realm @nick/craft, #1097): the skills
//! and rubric files they name are held to nothing here, since a doc may tell of a developer skill.

use std::path::Path;

use super::Report;
use super::deliveries::{listed, unescape_js_delims};
use super::inventory::names;
use super::refs::{FOREIGN, foreign_dependencies};
use super::scan::{Scan, md_files};

/// Prose docs the decoupling touched; not integrations/shared/, whose tests carry the foreign prefix on purpose, nor
/// docs/, a historical design archive.
const DOCS: [&str; 6] = [
    "README.md",
    DEVELOPER_README,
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

pub const README: &str = "README.md";
pub const CODEX_README: &str = "integrations/codex/README.md";
/// The README of the developer plugin, on every host the same (realm @nick/craft, node #924).
pub const DEVELOPER_README: &str = "integrations/developer/README.md";
pub const EVALS: &str = "evals/evals.json";
/// The files read for their references alone, each a source of its own.
const TEXTS: [&str; 7] = [
    README,
    CODEX_README,
    DEVELOPER_README,
    "integrations/opencode/README.md",
    EVALS,
    "evals/README.md",
    // The binary writes it into the run store.
    "cli/crates/craft-store/src/store-readme.md",
];
/// The human's docs, every Markdown file under it read as [`TEXTS`] are.
pub const DOCS_DIR: &str = "docs";
/// The review's data, every JSON file in each read as [`TEXTS`] are.
const DATA: [&str; 2] = ["content/profiles", "content/schemas"];

/// The references of [`TEXTS`], [`DOCS_DIR`] and [`DATA`], a text or a directory that is not there refused.
fn references(scan: &Scan<'_>, report: &mut Report) {
    for file in TEXTS {
        refer(scan, file, file, report);
    }
    for f in listed(scan, DOCS_DIR, md_files, report) {
        refer(scan, DOCS_DIR, &format!("{DOCS_DIR}/{f}"), report);
    }
    for dir in DATA {
        for f in listed(scan, dir, |d| names(d, ".json", false), report) {
            refer(scan, dir, &format!("{dir}/{f}"), report);
        }
    }
}

/// The references of `file`, one of `source`'s, a JSON one's read past the escapes of its strings.
fn refer(scan: &Scan<'_>, source: &'static str, file: &str, report: &mut Report) {
    if let Some(mut src) = scan.read(Path::new(file), file, report) {
        if file.ends_with(".json") {
            src = unescape_js_delims(&src);
        }
        scan.refer(source, file, file, &src, report);
    }
}

/// Each doc's foreign references, each manifest's foreign dependencies, and the references of the texts read for them
/// alone.
pub fn check(scan: &Scan<'_>, report: &mut Report) {
    references(scan, report);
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
