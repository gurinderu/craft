//! Every table entry that excuses nothing is swept, in the directions the pairing walk cannot reach.

use super::super::agents::Agents;
use super::super::compare::describe;
use super::super::sweeps::port_only_problems;
use super::super::tables::{Excuses, Tables};
use super::{TWO_GROUPS, VERDICT, VERDICT_RUBRIC, content, parity};

#[test]
fn a_stale_excuse_for_a_deleted_root_file_is_caught() {
    let problems = parity(
        &Agents::default(),
        &Agents::default(),
        &[("ghost-reviewer", "deleted")],
    );
    assert_eq!(
        problems,
        [
            "UNPAIRED_BY_DESIGN has an entry for \"ghost-reviewer\", but it exists on neither side — drop the entry"
        ]
    );
}

#[test]
fn a_stale_excuse_for_an_opencode_only_agent_is_premise_false() {
    let port = Agents::from([("opencode-only", VERDICT_RUBRIC)]);
    let problems = parity(
        &Agents::default(),
        &port,
        &[("opencode-only", "no Nix profile")],
    );
    assert!(
        problems.iter().any(|p| p.contains("UNPAIRED_BY_DESIGN")
            && p.contains("opencode-only")
            && p.contains("premise")),
        "{problems:?}"
    );
}

#[test]
fn a_port_of_nothing_is_caught() {
    let problems = parity(
        &Agents::default(),
        &Agents::from([("ghost", VERDICT_RUBRIC)]),
        &[],
    );
    assert_eq!(
        problems,
        [
            "integrations/opencode/agents/ghost.md has no counterpart under integrations/claude-code/agents/ — a port of nothing"
        ]
    );
}

#[test]
fn an_exemption_no_pair_carries_is_dead_and_an_unpaired_agent_still_diverges() {
    let dead = content(
        &Agents::default(),
        &Agents::default(),
        TWO_GROUPS,
        &[("ghost-reviewer", &[("evidence", "deleted")])],
    );
    assert_eq!(dead.len(), 1);
    assert!(
        dead[0].contains("REQUIREMENT_EXEMPTIONS")
            && dead[0].contains("ghost-reviewer")
            && dead[0].contains("no agent pair")
    );
    let solo = Agents::from([("solo", VERDICT_RUBRIC)]);
    let root_only = content(
        &solo,
        &Agents::default(),
        TWO_GROUPS,
        &[("solo", &[("evidence", "waiting")])],
    );
    assert!(
        root_only
            .iter()
            .any(|p| p.contains("REQUIREMENT_EXEMPTIONS") && p.contains("solo")),
        "{root_only:?}"
    );
    assert!(
        root_only
            .iter()
            .any(|p| p.contains("ships only for Claude Code")),
        "{root_only:?}"
    );
}

#[test]
fn an_exemption_naming_a_group_the_registry_lacks_is_dead_whatever_its_name() {
    let pair = || Agents::from([("rust-reviewer", VERDICT_RUBRIC)]);
    for group in ["evidnce", "toString"] {
        let problems = content(
            &pair(),
            &pair(),
            TWO_GROUPS,
            &[("rust-reviewer", &[(group, "a typo")])],
        );
        assert_eq!(
            problems,
            [format!(
                "rust-reviewer: REQUIREMENT_EXEMPTIONS excuses a group \"{group}\" that is not in the REQUIREMENTS registry — the entry is never consulted; drop it"
            )]
        );
    }
}

#[test]
fn an_opencode_only_agent_is_excused_with_its_reason_and_the_excuse_goes_stale_both_ways() {
    let body = "One task, read-only.\n";
    let only: Excuses<'_> = &[("solo", "a reason")];
    let solo = || Agents::from([("solo", body)]);
    assert!(port_only_problems(&Agents::default(), &solo(), only).is_empty());
    assert_eq!(
        port_only_problems(&solo(), &solo(), only),
        [
            "PORT_ONLY_BY_DESIGN excuses \"solo\" as OpenCode-only, but integrations/claude-code/agents/ carries it — drop the entry"
        ]
    );
    assert_eq!(
        port_only_problems(&Agents::default(), &Agents::default(), only),
        [
            "PORT_ONLY_BY_DESIGN has an entry for \"solo\", but integrations/opencode/agents/ does not carry it — drop the entry"
        ]
    );
    let excused = Tables {
        unpaired: &[],
        port_only: only,
        requirements: VERDICT,
        exemptions: &[],
    };
    assert!(
        describe(&Agents::default(), &solo(), &excused)
            .problems
            .is_empty(),
        "an excused one is no port of nothing"
    );
    let stray = parity(&Agents::default(), &Agents::from([("stray", body)]), &[]);
    assert!(
        stray[0].contains("a port of nothing"),
        "an unexcused one still is"
    );
}
