//! How many names each scan read. The shipped texts hold some of each kind, so a scan that read none understood
//! nothing — a prefix renamed past [`crate::plugins`], say — and is a problem, not a pass.

use std::collections::BTreeMap;

use super::scan::ENGINES;
use super::{AGENTS, Report, SKILLS};
use crate::plugins::PLUGINS;

pub const REFERENCE: &str = "reference";
pub const LAUNCH: &str = "launch name";
pub const ARGUMENT: &str = "launch argument";

/// Where each kind must be found at least once.
const EXPECTED: [(&str, &str); 5] = [
    (SKILLS, REFERENCE),
    (AGENTS, REFERENCE),
    (ENGINES, REFERENCE),
    (SKILLS, LAUNCH),
    (SKILLS, ARGUMENT),
];

#[derive(Default)]
pub struct Seen(BTreeMap<(&'static str, &'static str), usize>);

impl Seen {
    pub fn add(&mut self, dir: &'static str, kind: &'static str, found: usize) {
        *self.0.entry((dir, kind)).or_default() += found;
    }
}

/// Each expected kind of name no text of its directory held.
pub fn check(report: &mut Report) {
    for (dir, kind) in EXPECTED {
        if report.seen.0.get(&(dir, kind)).is_none_or(|n| *n == 0) {
            report.fail(
                &format!("{dir}/"),
                [format!(
                    "no {kind} under `{}:` read — nothing was checked (this is a misconfiguration, not a pass)",
                    PLUGINS.join(":`, `")
                )],
            );
        }
    }
}
