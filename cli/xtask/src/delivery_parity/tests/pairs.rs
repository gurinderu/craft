//! Each agent against its port on the verdict group: the defect that happened first — a fix for Claude Code did not
//! reach the port, and an unrun Miri reported Clean there.

use super::super::agents::Agents;
use super::super::tables::Excuses;
use super::{MACHINE_LINE, MIRI_ROOT, TWO_GROUPS, VERDICT_RUBRIC, content, parity};

fn miri_port() -> Agents {
    let port = format!(
        "Rate: **Clean** if Miri ran and found nothing, **UB-found** otherwise.\n{MACHINE_LINE}"
    );
    Agents::from([("rust-miri", port.as_str())])
}

#[test]
fn a_port_that_lost_the_incomplete_path_is_caught_though_it_enumerates_the_token() {
    let problems = parity(&Agents::from([("rust-miri", MIRI_ROOT)]), &miri_port(), &[]);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].contains("rust-miri"));
    assert!(problems[0].contains(
        "claude-code/agents/ can report incomplete and integrations/opencode/agents/ cannot"
    ));
    let all = content(
        &Agents::from([("rust-miri", MIRI_ROOT)]),
        &miri_port(),
        TWO_GROUPS,
        &[],
    );
    assert_eq!(
        all, problems,
        "the full registry reports it byte for byte as the verdict group does"
    );
}

#[test]
fn the_machine_line_alone_is_not_a_divergence() {
    let rubric = "Rate **Healthy** / **Concerns** / **At-risk**, or `INCOMPLETE (not run)` if no graph was built.";
    let port = format!("{rubric}\n{MACHINE_LINE}");
    let problems = parity(
        &Agents::from([("rust-architecture-reviewer", rubric)]),
        &Agents::from([("rust-architecture-reviewer", port.as_str())]),
        &[],
    );
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn an_outcome_the_port_gained_is_caught_too() {
    let root = Agents::from([(
        "rust-reviewer",
        "Verdicts: **Approve** / **Block**, or `INCOMPLETE (not run)`.",
    )]);
    let port = Agents::from([("rust-reviewer", VERDICT_RUBRIC)]);
    let problems = parity(&root, &port, &[]);
    assert_eq!(problems.len(), 1);
    assert!(problems[0].contains(
        "opencode/agents/ can report concern and integrations/claude-code/agents/ cannot"
    ));
}

#[test]
fn an_unpaired_agent_must_be_excused_by_name_and_the_excuse_expires() {
    let excuse: Excuses<'_> = &[("nix-reviewer", "no Nix profile in OpenCode")];
    let surprise = parity(
        &Agents::from([("rust-semver", VERDICT_RUBRIC)]),
        &Agents::default(),
        &[],
    );
    assert_eq!(surprise.len(), 1);
    assert!(surprise[0].contains("ships only for Claude Code"));
    let nix = Agents::from([("nix-reviewer", VERDICT_RUBRIC)]);
    assert!(parity(&nix, &Agents::default(), excuse).is_empty());
    let stale = parity(
        &nix,
        &Agents::from([("nix-reviewer", VERDICT_RUBRIC)]),
        excuse,
    );
    assert_eq!(stale.len(), 1);
    assert!(
        stale[0].contains("UNPAIRED_BY_DESIGN") && stale[0].contains("now exists — drop the entry")
    );
}

#[test]
fn a_second_unrelated_allowlist_entry_does_not_disturb_a_test_about_something_else() {
    let body = "Verdicts: **Approve** / **Block**, or `INCOMPLETE (not run)`.";
    let root = Agents::from([
        ("rust-reviewer", body),
        ("nix-reviewer", body),
        ("some-other-agent", body),
    ]);
    let port = Agents::from([("rust-reviewer", body)]);
    let two: Excuses<'_> = &[
        ("nix-reviewer", "reason one"),
        ("some-other-agent", "reason two"),
    ];
    assert!(parity(&root, &port, two).is_empty());
}
