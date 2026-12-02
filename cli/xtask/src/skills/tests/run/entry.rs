//! The entry skill's bodies held to the switch and to the routes their hosts ship, each defect planted in a clean
//! copy and named at its place.
#![cfg(unix)]

use std::fs;

use super::super::super::run;
use super::{SHIPPED, append, copy_of};
use crate::cli::{FAILED, PASSED};
use crate::scratch::{put, run as check};

#[test]
fn an_entry_body_whose_frontmatter_differs_names_a_dangling_skill_or_is_gone_fails() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let pi = "integrations/pi/skills/craft/SKILL.md";
    let text = fs::read_to_string(p.join(pi)).unwrap();
    let foreign = "\nsuperpowers:brainstorming\n";
    put(
        p,
        pi,
        &format!(
            "{}{foreign}",
            text.replacen("Load it before", "Load it after", 1)
        ),
    );
    append(
        p,
        "skills/craft/codex.md",
        &format!("\nSee craft:no-such-skill.{foreign}"),
    );
    fs::remove_file(p.join("integrations/opencode/skills/craft/SKILL.md")).unwrap();
    let r = check(run, p, &[]);
    assert_eq!(r.code, FAILED);
    let mut got: Vec<&str> = r.err.lines().collect();
    got.sort_unstable();
    assert_eq!(got.len(), 5, "{}", r.err);
    assert!(
        got[0].starts_with("FAIL  integrations/opencode/skills/craft/SKILL.md :: cannot be read: "),
        "{}",
        r.err
    );
    // A foreign reference once each: the skill walk reads the body beside the switch, the entry check the other.
    assert_eq!(
        got[1..],
        [
            "FAIL  integrations/pi/skills/craft/SKILL.md :: foreign plugin ref superpowers:brainstorming (craft is self-contained)",
            "FAIL  integrations/pi/skills/craft/SKILL.md :: frontmatter differs from skills/craft/SKILL.md's — every host must load the entry skill by the same name and description",
            "FAIL  skills/craft/codex.md :: dangling craft:no-such-skill",
            "FAIL  skills/craft/codex.md :: foreign plugin ref superpowers:brainstorming (craft is self-contained)",
        ]
    );
}

/// Replaces each `(from, to)` in `rel`, each found exactly once.
fn swap(root: &std::path::Path, rel: &str, pairs: &[(&str, &str)]) {
    let mut text = fs::read_to_string(root.join(rel)).unwrap();
    for (from, to) in pairs {
        assert_eq!(text.matches(from).count(), 1, "{rel}: {from}");
        text = text.replacen(from, to, 1);
    }
    put(root, rel, &text);
}

#[test]
fn an_entry_body_that_routes_to_a_skill_tool_or_command_its_host_does_not_ship_fails() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let opencode = "integrations/opencode/skills/craft/SKILL.md";
    swap(
        p,
        opencode,
        &[
            ("the `retro` skill", "the `retros` skill"),
            (
                "the `rust-review`, `nix-review`",
                "the `rust-review`, `nix-reviews`",
            ),
            ("the `review` tool (", "the `reviews` tool ("),
            ("(`/audit`)", "(`/audits`)"),
        ],
    );
    let pi = "integrations/pi/skills/craft/SKILL.md";
    swap(
        p,
        pi,
        &[
            ("`skills/retro`", "`skills/retros`"),
            ("(`/skill:craft-review`)", "(`/skill:craft-reviews`)"),
            (
                "the `craft_review` tool, as",
                "the `craft_reviews` tool, as",
            ),
            (
                "this one and the `craft-review` skill",
                "this one and the `memory` skill",
            ),
        ],
    );
    let r = check(run, p, &[]);
    assert_eq!(r.code, FAILED);
    let mut got: Vec<&str> = r.err.lines().collect();
    got.sort_unstable();
    assert_eq!(
        got,
        [
            "FAIL  integrations/opencode/skills/craft/SKILL.md :: routes to the command `/audits`, which this host does not ship",
            "FAIL  integrations/opencode/skills/craft/SKILL.md :: routes to the skill `nix-reviews`, which this host does not load",
            "FAIL  integrations/opencode/skills/craft/SKILL.md :: routes to the skill `retros`, which this host does not load",
            "FAIL  integrations/opencode/skills/craft/SKILL.md :: routes to the tool `reviews`, which integrations/opencode/plugin/tools.ts does not register",
            "FAIL  integrations/pi/skills/craft/SKILL.md :: routes to `skills/retros`, which is no skill",
            "FAIL  integrations/pi/skills/craft/SKILL.md :: routes to the command `/skill:craft-reviews`, which this host does not load",
            "FAIL  integrations/pi/skills/craft/SKILL.md :: routes to the skill `memory`, which this host does not load",
            "FAIL  integrations/pi/skills/craft/SKILL.md :: routes to the tool `craft_reviews`, which integrations/pi/pi-extension.mjs does not register",
        ]
    );
}

#[test]
fn a_host_whose_tools_cannot_be_read_fails_at_that_file() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    fs::remove_file(p.join("integrations/pi/pi-extension.mjs")).unwrap();
    let r = check(run, p, &[]);
    assert_eq!(r.code, FAILED);
    let got: Vec<&str> = r.err.lines().collect();
    assert_eq!(got.len(), 2, "{}", r.err);
    assert!(
        got[0].starts_with("FAIL  integrations/pi/pi-extension.mjs :: cannot be read: "),
        "{}",
        r.err
    );
    assert_eq!(
        got[1],
        "FAIL  integrations/pi/skills/craft/SKILL.md :: routes to the tool `craft_review`, which integrations/pi/pi-extension.mjs does not register"
    );
}

#[test]
fn an_opencode_body_that_routes_to_a_skill_its_package_leaves_out_fails() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let opencode = "integrations/opencode/skills/craft/SKILL.md";
    append(
        p,
        opencode,
        "\nRun it with the `codex-review` skill, as `skills/codex-review` says.\n",
    );
    let r = check(run, p, &[]);
    assert_eq!(r.code, FAILED);
    let mut got: Vec<&str> = r.err.lines().collect();
    got.sort_unstable();
    assert_eq!(
        got,
        [
            "FAIL  integrations/opencode/skills/craft/SKILL.md :: routes to `skills/codex-review`, which this host does not ship",
            "FAIL  integrations/opencode/skills/craft/SKILL.md :: routes to the skill `codex-review`, which this host does not load",
        ]
    );
}

#[test]
fn every_name_of_a_list_with_a_serial_comma_is_a_route() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    let opencode = "integrations/opencode/skills/craft/SKILL.md";
    swap(
        p,
        opencode,
        &[(
            "the `rust-review`, `nix-review` or `sql-review` skill",
            "the `rust-reviews`, `nix-review`, or `sql-review` skill",
        )],
    );
    append(
        p,
        opencode,
        "\nSee the `no-such`, `memory`, and `retro` skills.\n",
    );
    let r = check(run, p, &[]);
    assert_eq!(r.code, FAILED);
    let mut got: Vec<&str> = r.err.lines().collect();
    got.sort_unstable();
    assert_eq!(
        got,
        [
            "FAIL  integrations/opencode/skills/craft/SKILL.md :: routes to the skill `no-such`, which this host does not load",
            "FAIL  integrations/opencode/skills/craft/SKILL.md :: routes to the skill `rust-reviews`, which this host does not load",
        ]
    );
}

#[test]
fn an_opencode_body_may_name_the_hosts_own_tools_and_commands() {
    let root = copy_of(&SHIPPED);
    let p = root.path();
    append(
        p,
        "integrations/opencode/skills/craft/SKILL.md",
        "\nHand it on with the `subagent` tool (the `task` tool on 1.x) after the `skill` tool; OpenCode's own `/review` is not craft's.\n",
    );
    let r = check(run, p, &[]);
    assert_eq!((r.code, r.err.as_str()), (PASSED, ""));
}
