//! What a shipped text keeps on purpose under one of craft's prefixes though the check would refuse it, now or once the
//! plugin is renamed, each with its reason: a literal name, a prefix with none after it, or an install command's plugin.
//! A place is one file and the name as [`super::refs::Refs`] reads it there; one that no longer occurs is refused, so the list never outlives what
//! it excuses.

use super::Report;
use super::deliveries::{BINARY, HOST};
use super::docs::DOCS_DIR;
use super::seen::REFERENCE;

#[derive(Debug, PartialEq, Eq)]
pub struct Exception {
    /// The source `file` is read with, as [`super::seen`] counts it.
    pub source: &'static str,
    pub file: &'static str,
    pub name: &'static str,
    pub reason: &'static str,
}

pub static EXCEPTIONS: [Exception; 4] = [
    Exception {
        source: BINARY,
        file: "cli/bin/craft/src/runs/render/retro/cycles.rs",
        name: "craft:develop",
        reason: "the heading over the cycles older records hold, by the name the retired skill had",
    },
    Exception {
        source: BINARY,
        file: "cli/crates/craft-store/src/retro/signals.rs",
        name: "craft:{id}-reviewer",
        reason: "rebuilds the agent types older records count by profile id, by the names they ran under",
    },
    Exception {
        source: HOST,
        file: "integrations/opencode/plugin/plugin-content.ts",
        name: "craft:",
        reason: "the word a log line opens with, told in a comment, and no plugin's prefix",
    },
    Exception {
        source: DOCS_DIR,
        file: "docs/observability.md",
        name: "craft:develop",
        reason: "the retired skill whose cycles older records hold, by the name it had",
    },
];

/// Whether `name` in `file` is an exception; one that is, is told to `report` as met.
pub fn excused(file: &str, name: &str, report: &mut Report) -> bool {
    let found = EXCEPTIONS.iter().find(|e| e.file == file && e.name == name);
    report.excused.extend(found);
    found.is_some()
}

/// Each exception no text read held. A source no reference but an exception was read in is refused by itself and tells
/// nothing of its exceptions.
pub fn check(report: &mut Report) {
    for e in &EXCEPTIONS {
        if report.seen.any(e.source, REFERENCE) && !report.excused.contains(&e) {
            report.fail(
                e.file,
                [format!(
                    "no longer holds `{}`, an exception ({}) — drop it from cli/xtask/src/skills/exceptions.rs",
                    e.name, e.reason
                )],
            );
        }
    }
}
