//! The gate that compares the two deliveries, shown firing, and the fixtures its tests share.

use std::path::Path;

use super::agents::{Agents, read_agents};
use super::compare::describe;
use super::tables::{Excuses, Exemptions, Group, OUTCOMES, Registry, Tables};

mod agents;
mod form;
mod groups;
mod pairs;
mod reach;
mod run;
mod sweeps;
mod vocabulary;

/// What an OpenCode agent must end with: it enumerates all four tokens, which is what makes a token count blind.
const MACHINE_LINE: &str = "End with `VERDICT: X` where X is exactly one of the four tokens `APPROVE`, `WARNING`, `BLOCK`, `INCOMPLETE`.";
const VERDICT_RUBRIC: &str =
    "Verdicts: **Approve** / **Warning** / **Block**, or `INCOMPLETE (not run)`.";
const MIRI_ROOT: &str = "Rate: **Clean** if Miri ran and found nothing, **UB-found** ⛔ Block otherwise.\nIf nightly or miri is missing, report `INCOMPLETE (not run)` — an unrun Miri is never Clean.";
const EVIDENCE_GROUP: Group<'static> = &[("evidence", &["Evidence of work", "Proof the gate ran"])];
const TWO_GROUPS: Registry<'static> = &[("verdict", OUTCOMES), ("evidence", EVIDENCE_GROUP)];
const VERDICT: Registry<'static> = &[("verdict", OUTCOMES)];

fn tables<'a>(
    unpaired: Excuses<'a>,
    requirements: Registry<'a>,
    exemptions: Exemptions<'a>,
) -> Tables<'a> {
    Tables {
        unpaired,
        port_only: &[],
        requirements,
        exemptions,
    }
}

/// The verdict group alone, no exemptions.
fn parity(root: &Agents, port: &Agents, unpaired: Excuses<'_>) -> Vec<String> {
    describe(root, port, &tables(unpaired, VERDICT, &[])).problems
}

/// A registry and exemptions, nothing excused as unpaired.
fn content(
    root: &Agents,
    port: &Agents,
    requirements: Registry<'_>,
    exemptions: Exemptions<'_>,
) -> Vec<String> {
    describe(root, port, &tables(&[], requirements, exemptions)).problems
}

/// The checkout's two deliveries.
fn real() -> (Agents, Agents) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |d: &str| read_agents(&root.join(d)).unwrap();
    (
        read("integrations/claude-code/agents"),
        read("integrations/opencode/agents"),
    )
}

/// One agent with the verdict rubric on both sides.
fn pair() -> (Agents, Agents) {
    (
        Agents::from([("rust-reviewer", VERDICT_RUBRIC)]),
        Agents::from([("rust-reviewer", VERDICT_RUBRIC)]),
    )
}
