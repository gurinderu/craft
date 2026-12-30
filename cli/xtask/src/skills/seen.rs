//! How many names each scan read, an exception (`super::exceptions`), a prefix with no literal name after it and an
//! install command's plugin (`craft@craft`) not counted. The shipped texts hold some of each kind, so a scan that read none understood
//! nothing — a prefix renamed past [`crate::plugins`], say — and is a problem, not a pass.

use std::collections::BTreeMap;
use std::path::Path;

use super::deliveries::{BINARY, HOST, PROMPTS};
use super::docs::{CODEX_README, DOCS_DIR, EVALS, README};
use super::scan::ENGINES;
use super::{AGENTS, Report, SKILLS};
use crate::plugins::PLUGINS;

pub const REFERENCE: &str = "reference";
pub const LAUNCH: &str = "launch name";
pub const ARGUMENT: &str = "launch argument";

/// Where each kind must be found at least once: a directory, a file, or [`BINARY`] and [`HOST`] by what they are. The
/// other hosts' texts (`HOST_TEXTS`) and the rest of what `super::docs` reads are not here: the shipped ones may hold no
/// reference.
const EXPECTED: [(&str, &str); 12] = [
    (SKILLS, REFERENCE),
    (AGENTS, REFERENCE),
    (ENGINES, REFERENCE),
    (PROMPTS, REFERENCE),
    (BINARY, REFERENCE),
    (HOST, REFERENCE),
    (README, REFERENCE),
    (DOCS_DIR, REFERENCE),
    (CODEX_README, REFERENCE),
    (EVALS, REFERENCE),
    (SKILLS, LAUNCH),
    (SKILLS, ARGUMENT),
];

#[derive(Default)]
pub struct Seen(BTreeMap<(&'static str, &'static str), usize>);

impl Seen {
    pub fn add(&mut self, dir: &'static str, kind: &'static str, found: usize) {
        *self.0.entry((dir, kind)).or_default() += found;
    }

    pub fn any(&self, dir: &'static str, kind: &'static str) -> bool {
        self.0.get(&(dir, kind)).is_some_and(|n| *n > 0)
    }
}

/// Each expected kind of name no text of its source held.
pub fn check(report: &mut Report) {
    for (dir, kind) in EXPECTED {
        if !report.seen.any(dir, kind) {
            let file = Path::new(dir).extension().is_some();
            let slash = if file || [BINARY, HOST].contains(&dir) {
                ""
            } else {
                "/"
            };
            report.fail(
                &format!("{dir}{slash}"),
                [format!(
                    "no {kind} under `{}:` read — nothing was checked (this is a misconfiguration, not a pass)",
                    PLUGINS.join(":`, `")
                )],
            );
        }
    }
}
