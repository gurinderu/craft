//! Requirement groups beyond the outcome set, and the (agent, group) exemptions, on a synthetic group so they do not
//! depend on any future group existing.

use super::super::agents::Agents;
use super::super::compare::describe;
use super::super::tables::{Exemptions, Registry};
use super::{TWO_GROUPS, VERDICT_RUBRIC, content, pair, tables};

#[test]
fn a_group_phrase_reachable_on_one_side_is_one_problem_naming_group_and_agent_both_ways() {
    let with = format!("{VERDICT_RUBRIC}\nEvery finding carries Evidence of work.");
    let root = Agents::from([("rust-reviewer", with.as_str())]);
    let port = Agents::from([("rust-reviewer", VERDICT_RUBRIC)]);
    let problems = content(&root, &port, TWO_GROUPS, &[]);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains("rust-reviewer") && problems[0].contains("\"evidence\""));
    assert!(problems[0].contains(
        "claude-code/agents/ can report evidence and integrations/opencode/agents/ cannot"
    ));
    let mirrored = content(&port, &root, TWO_GROUPS, &[]);
    assert_eq!(mirrored.len(), 1);
    assert!(mirrored[0].contains(
        "opencode/agents/ can report evidence and integrations/claude-code/agents/ cannot"
    ));
}

#[test]
fn synonym_phrases_from_one_group_are_parity() {
    let a = format!("{VERDICT_RUBRIC}\nEvery finding carries Evidence of work.");
    let b = format!("{VERDICT_RUBRIC}\nEvery finding carries Proof the gate ran.");
    let problems = content(
        &Agents::from([("rust-reviewer", a.as_str())]),
        &Agents::from([("rust-reviewer", b.as_str())]),
        TWO_GROUPS,
        &[],
    );
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn an_exemption_silences_its_cell_and_expires_once_both_sides_reach_the_group() {
    let exemptions: Exemptions<'_> =
        &[("rust-reviewer", &[("evidence", "ships to the port next")])];
    let with = format!("{VERDICT_RUBRIC}\nEvery finding carries Evidence of work.");
    let root = Agents::from([("rust-reviewer", with.as_str())]);
    let one_sided = content(
        &root,
        &Agents::from([("rust-reviewer", VERDICT_RUBRIC)]),
        TWO_GROUPS,
        exemptions,
    );
    assert!(one_sided.is_empty(), "{one_sided:?}");
    let stale = content(
        &root,
        &Agents::from([("rust-reviewer", with.as_str())]),
        TWO_GROUPS,
        exemptions,
    );
    assert_eq!(stale.len(), 1);
    for part in [
        "rust-reviewer",
        "\"evidence\"",
        "REQUIREMENT_EXEMPTIONS",
        "drop the entry",
    ] {
        assert!(stale[0].contains(part), "{part}: {}", stale[0]);
    }
}

#[test]
fn an_exemption_goes_stale_on_identical_partial_reach_by_design() {
    let two_key: Registry<'_> = &[(
        "things",
        &[("a", &["Alpha clause"]), ("b", &["Beta clause"])],
    )];
    let body = "Both sides carry the Alpha clause and nothing else.";
    let pair = Agents::from([("rust-reviewer", body)]);
    let exemptions: Exemptions<'_> = &[("rust-reviewer", &[("things", "Beta lands next")])];
    let problems = content(
        &pair,
        &Agents::from([("rust-reviewer", body)]),
        two_key,
        exemptions,
    );
    assert_eq!(problems.len(), 1, "{problems:?}");
    for part in [
        "REQUIREMENT_EXEMPTIONS",
        "\"things\"",
        "identically",
        "drop the entry",
    ] {
        assert!(problems[0].contains(part), "{part}: {}", problems[0]);
    }
}

#[test]
fn an_exemption_on_a_group_neither_delivery_reaches_stays_quiet() {
    let body = Agents::from([("a", "nothing relevant")]);
    let group: Registry<'_> = &[("g", &[("k", &["Alpha clause"])])];
    let exemptions: Exemptions<'_> = &[("a", &[("g", "lands later")])];
    assert!(
        content(
            &body,
            &Agents::from([("a", "nothing relevant")]),
            group,
            exemptions
        )
        .is_empty()
    );
}

#[test]
fn a_root_only_agent_named_like_a_javascript_prototype_member_is_flagged() {
    let problems = content(
        &Agents::from([("constructor", VERDICT_RUBRIC)]),
        &Agents::default(),
        TWO_GROUPS,
        &[],
    );
    assert!(
        problems.iter().any(
            |p| p.contains("integrations/claude-code/agents/constructor.md")
                && p.contains("ships only for Claude Code")
        ),
        "{problems:?}"
    );
}

#[test]
fn a_malformed_table_is_reported_alone_and_says_so() {
    let (root, port) = pair();
    let clean = describe(&root, &port, &tables(&[], TWO_GROUPS, &[]));
    assert!(!clean.malformed && clean.problems.is_empty());
    let ghost = Agents::from([("ghost", VERDICT_RUBRIC)]);
    let broken = describe(
        &ghost,
        &Agents::default(),
        &tables(&[], TWO_GROUPS, &[("rust-reviewer", &[])]),
    );
    assert!(broken.malformed);
    assert_eq!(
        broken.problems.len(),
        1,
        "nothing compared beside it: {:?}",
        broken.problems
    );
    assert!(broken.problems[0].starts_with("REQUIREMENT_EXEMPTIONS entry \"rust-reviewer\""));
}
