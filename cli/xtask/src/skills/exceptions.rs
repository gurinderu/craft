//! The literal names a shipped text keeps though they name nothing craft ships, each with its reason. A place is one
//! file and the name as written there; one that no longer occurs is refused, so the list never outlives what it excuses.

use super::Report;
use super::deliveries::BINARY;
use super::seen::REFERENCE;

#[derive(Debug, PartialEq, Eq)]
pub struct Exception {
    pub file: &'static str,
    pub name: &'static str,
    pub reason: &'static str,
}

pub static EXCEPTIONS: [Exception; 1] = [Exception {
    file: "cli/bin/craft/src/runs/render/retro/cycles.rs",
    name: "craft:develop",
    reason: "the heading over the cycles older records hold, by the name the retired skill had",
}];

/// Whether `name` in `file` is an exception; one that is, is told to `report` as met.
pub fn excused(file: &str, name: &str, report: &mut Report) -> bool {
    let found = EXCEPTIONS.iter().find(|e| e.file == file && e.name == name);
    report.excused.extend(found);
    found.is_some()
}

/// Each exception no text read held. A binary no reference but an exception was read in, where every exception is, is
/// refused by itself and tells nothing of them.
pub fn check(report: &mut Report) {
    if !report.seen.any(BINARY, REFERENCE) {
        return;
    }
    for e in &EXCEPTIONS {
        if !report.excused.contains(&e) {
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
