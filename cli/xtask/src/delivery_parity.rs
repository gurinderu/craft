//! `cargo xtask check-delivery-parity`: every review agent ships twice, under integrations/claude-code/agents/ and
//! integrations/opencode/agents/, its two bodies kept by hand; this holds them to the same required content. Not the
//! bodies, whose contracts differ on purpose, and not counts: per requirement group, the set of keys each body can
//! reach in its rubric's words — a verdict one side can report and the other cannot is a whole outcome missing from
//! one delivery (realm @nick/craft, node #57). The ceiling: a phrase is found anywhere in the body, prose included, so
//! this proves the phrase is reachable, not that a working path acts on it; and each group's table is closed — a
//! word an engine starts relying on that no group names is invisible here.

use std::io::{self, Write};
use std::path::Path;

use crate::checks::no_arguments;
use crate::cli::{FAILED, PASSED};

mod agents;
mod compare;
mod form;
mod reach;
mod sweeps;
mod tables;

use agents::read_agents;
use tables::{REAL, Tables};

pub const NAME: &str = "check-delivery-parity";

const ROOT_AGENTS: &str = "integrations/claude-code/agents";
const PORT_AGENTS: &str = "integrations/opencode/agents";
const ROOT: &str = "integrations/claude-code/agents/";
const PORT: &str = "integrations/opencode/agents/";

pub fn run(
    root: &Path,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    if let Some(code) = no_arguments(NAME, args, err)? {
        return Ok(code);
    }
    run_with(root, &REAL, out, err)
}

/// The check over `root` by the tables given.
fn run_with(
    root: &Path,
    tables: &Tables<'_>,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let read = read_agents(&root.join(ROOT_AGENTS))
        .and_then(|r| read_agents(&root.join(PORT_AGENTS)).map(|p| (r, p)));
    let (claude, port) = match read {
        Ok(both) => both,
        Err(e) => {
            writeln!(err, "FAIL  {e}")?;
            return Ok(FAILED);
        }
    };
    if claude.is_empty() {
        writeln!(
            err,
            "FAIL  {ROOT_AGENTS}/ :: no agent files found — the checker would pass vacuously"
        )?;
        return Ok(FAILED);
    }
    let described = compare::describe(&claude, &port, tables);
    let mut problems = sweeps::port_only_problems(&claude, &port, tables.port_only);
    problems.extend(described.problems);
    for p in &problems {
        writeln!(err, "FAIL  delivery parity :: {p}")?;
    }
    if described.malformed {
        writeln!(out, "configuration malformed — nothing compared")?;
    } else {
        let paired = claude.names().filter(|n| port.has(n)).count();
        writeln!(
            out,
            "compared {paired} agent pair(s) across {} Claude Code and {} OpenCode agents, over {} requirement group(s)",
            claude.len(),
            port.len(),
            tables.requirements.len()
        )?;
    }
    if problems.is_empty() {
        writeln!(out, "\nall clean")?;
        return Ok(PASSED);
    }
    writeln!(out, "\n{} problem(s)", problems.len())?;
    Ok(FAILED)
}

#[cfg(test)]
mod tests;
