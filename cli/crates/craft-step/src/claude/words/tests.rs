//! The notes and log lines, frozen as the retired JavaScript driver
//! (`integrations/shared/cli-review-task.mjs`, `agent-type-fallback.mjs`) said them, byte for byte.

use super::{is_missing, quiet, quote, retired, shipped, unshipped, unshipped_once};

#[test]
fn a_shipped_agents_note_says_its_first_failure_or_why_it_may_have_failed() {
    assert_eq!(
        shipped(
            1,
            2,
            "craft:rust-reviewer",
            Some("failed with \"Error: boom\"")
        ),
        "round 1: 2 task(s) on `craft:rust-reviewer` ran on the default agent type instead, without its rubric (the first failed with \"Error: boom\") — this run is weaker than a normal one, not broken."
    );
    assert_eq!(
        shipped(3, 1, "craft:nix-reviewer", None),
        "round 3: 1 task(s) on `craft:nix-reviewer` ran on the default agent type instead, without its rubric (the agent is not registered in this session, or it failed) — this run is weaker than a normal one, not broken."
    );
}

#[test]
fn an_unshipped_agents_note_names_its_token() {
    assert_eq!(
        unshipped(1, 2, "no-such-agent"),
        "round 1: 2 task(s) named `no-such-agent`, which this plugin does not ship, and ran on the default agent type — this run is weaker than a normal one, not broken."
    );
}

#[test]
fn the_lean_agents_fallback_is_a_log_line_that_says_it_is_no_weaker() {
    assert_eq!(
        quiet(2, 4, "craft:review-task", Some("returned nothing")),
        "round 2: 4 task(s) on `craft:review-task` ran on the default agent type instead (the first returned nothing) — the same prompt, so no weaker, only costlier: each such agent also loaded the session's skill listing and project instructions."
    );
}

#[test]
fn the_log_lines_say_a_retired_agent_and_an_unshipped_one() {
    assert_eq!(
        retired(
            "lens-a",
            "craft:rust-reviewer",
            "Error: Agent type 'craft:rust-reviewer' not found.\nAvailable: x"
        ),
        "⚠️ agent 'lens-a' as craft:rust-reviewer threw (Error: Agent type 'craft:rust-reviewer' not found. Available: x) — craft:rust-reviewer could not launch: it and every later task of this run go to the default agent type"
    );
    assert_eq!(
        unshipped_once("no-such-agent"),
        "⚠️ task agent 'no-such-agent' is not one this plugin ships — its tasks run on the default agent type"
    );
}

#[test]
fn a_quote_folds_whitespace_and_keeps_160_utf16_units() {
    assert_eq!(quote("  a\n\t b\u{feff} "), "a b");
    let long = format!("transient {}", "x".repeat(300));
    assert_eq!(quote(&long).encode_utf16().count(), 160);
    assert!(quote(&long).starts_with("transient xxx"));
    // An astral character is two units: 80 of them fill the quote.
    assert_eq!(quote(&"😀".repeat(100)).chars().count(), 80);
    assert_eq!(quote("short"), "short");
}

#[test]
fn only_a_not_found_about_the_agent_type_or_its_name_is_missing() {
    let name = "craft:rust-reviewer";
    assert!(is_missing(
        "Error: Agent type 'craft:rust-reviewer' not found. Available agents: general-purpose",
        name
    ));
    assert!(is_missing("AGENT TYPE x NOT FOUND", name));
    assert!(is_missing("craft:rust-reviewer: not found", name));
    assert!(!is_missing(
        "subagent \"craft:rust-reviewer\" is unknown to this runtime",
        name
    ));
    assert!(!is_missing("model claude-x not found", name));
    assert!(!is_missing(
        "agent type craft:rust-reviewer is unknown",
        name
    ));
    assert!(
        !is_missing("Craft:Rust-Reviewer not found", name),
        "the name is matched exactly"
    );
}
