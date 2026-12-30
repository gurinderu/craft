//! craft's entry skill (realm @nick/craft, node #854): the checkout's `skills/craft/SKILL.md` switches between hosts,
//! and each host's body — beside it, or in a delivery of its own — is what that host loads under the same name. Each
//! body opens with the switch's frontmatter, so every host loads the skill by the same description, and names only
//! skills, agents and workflows that exist: by reference (`craft:<slug>`, `super::carriers`), and in OpenCode's and
//! pi's own words by what that host ships ([`routes`]).

use std::path::Path;

use super::scan::Scan;
use super::{Report, SKILLS};

pub mod hosts;
pub mod routes;

pub const SWITCH: &str = "skills/craft/SKILL.md";
/// Each host's body: Claude Code's and Codex's beside the switch, OpenCode's and pi's in their deliveries.
pub const BODIES: [&str; 4] = [
    "skills/craft/claude-code.md",
    "skills/craft/codex.md",
    "integrations/opencode/skills/craft/SKILL.md",
    "integrations/pi/skills/craft/SKILL.md",
];

/// Each body's problems; nothing when the checkout has no entry skill.
pub fn check(scan: &Scan<'_>, report: &mut Report) {
    if !scan.root.join(SWITCH).exists() {
        return;
    }
    let Some(switch) = scan.read(Path::new(SWITCH), SWITCH, report) else {
        return;
    };
    let Some(want) = scan.patterns.strip.find(&switch).map(|m| m.as_str()) else {
        report.fail(SWITCH, ["no frontmatter block".to_owned()]);
        return;
    };
    for body in BODIES {
        let Some(src) = scan.read(Path::new(body), body, report) else {
            continue;
        };
        if scan.patterns.strip.find(&src).map(|m| m.as_str()) != Some(want) {
            report.fail(
                body,
                [format!(
                    "frontmatter differs from {SWITCH}'s — every host must load the entry skill by the same name and description"
                )],
            );
        }
        if let Some(host) = hosts::HOSTS.iter().find(|h| h.body == body) {
            scan.patterns
                .routes
                .dead(scan.root, host, &src, scan.skills, report);
        }
        // A body under skills/ is walked with its skill's other files; the others' references are read with their
        // host's texts (`super::deliveries`).
        if !body.starts_with(SKILLS) {
            report.fail(body, scan.foreign(&src));
        }
    }
}
