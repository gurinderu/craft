//! Every table entry that excuses nothing, swept in the directions the pairing walk cannot reach: an entry that
//! lingers unconsulted is a silence, not a reason.

use super::agents::Agents;
use super::tables::{Excuses, Tables, lookup};
use super::{PORT, ROOT};

/// OpenCode agents with no Claude Code counterpart and no OpenCode-only excuse.
pub fn orphans(root: &Agents, port: &Agents, port_only: Excuses<'_>) -> Vec<String> {
    port.names()
        .filter(|n| !root.has(n) && lookup(port_only, n).is_none())
        .map(|n| format!("{PORT}{n}.md has no counterpart under {ROOT} — a port of nothing"))
        .collect()
}

/// An excuse for an agent not shipped for Claude Code: its premise, "ships only for Claude Code", is false.
pub fn dead_unpaired(root: &Agents, port: &Agents, unpaired: Excuses<'_>) -> Vec<String> {
    let dead = |(name, _): &(&str, &str)| {
        if root.has(name) {
            None
        } else if port.has(name) {
            Some(format!(
                "UNPAIRED_BY_DESIGN excuses \"{name}\" as Claude-Code-only, but it ships only under {PORT} — the excuse's premise is now false; drop the entry"
            ))
        } else {
            Some(format!(
                "UNPAIRED_BY_DESIGN has an entry for \"{name}\", but it exists on neither side — drop the entry"
            ))
        }
    };
    unpaired.iter().filter_map(dead).collect()
}

/// An exemption the pairing walk never consults: no pair carries its agent, or the registry carries no such group.
pub fn dead_exemptions(root: &Agents, port: &Agents, t: &Tables<'_>) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, groups) in t.exemptions {
        if !root.has(name) || !port.has(name) {
            problems.push(format!("REQUIREMENT_EXEMPTIONS has an entry for \"{name}\", but no agent pair carries that name — the entry is never consulted; drop it"));
            continue;
        }
        problems.extend(groups.iter().filter(|(g, _)| lookup(t.requirements, g).is_none()).map(|(g, _)| {
            format!("{name}: REQUIREMENT_EXEMPTIONS excuses a group \"{g}\" that is not in the REQUIREMENTS registry — the entry is never consulted; drop it")
        }));
    }
    problems
}

/// Each OpenCode-only excuse that no longer holds: the agent has a Claude Code twin, or OpenCode no longer ships it.
pub fn port_only_problems(root: &Agents, port: &Agents, port_only: Excuses<'_>) -> Vec<String> {
    let stale = |(name, _): &(&str, &str)| {
        if root.has(name) {
            Some(format!(
                "PORT_ONLY_BY_DESIGN excuses \"{name}\" as OpenCode-only, but {ROOT} carries it — drop the entry"
            ))
        } else if port.has(name) {
            None
        } else {
            Some(format!(
                "PORT_ONLY_BY_DESIGN has an entry for \"{name}\", but {PORT} does not carry it — drop the entry"
            ))
        }
    };
    port_only.iter().filter_map(stale).collect()
}
