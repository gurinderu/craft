//! Each kind of defect planted in a checkout, named at its place.
#![cfg(unix)]

use std::fs;

use super::super::super::{DEVELOPER_README, run};
use super::{SHIPPED, append, copy_of};
use crate::cli::FAILED;
use crate::scratch::{dir, put, run as check};

#[test]
fn each_defect_planted_in_a_clean_copy_is_named_at_its_place() {
    let root = copy_of(&SHIPPED);
    put(
        root.path(),
        "skills/debugging/reference/x.md",
        "see [gone](missing.md) and superpowers:executing-plans\n",
    );
    append(
        root.path(),
        "integrations/claude-code/agents/rust-miri.md",
        "\nRun the `review` workflow.\n",
    );
    append(root.path(), "README.md", "superpowers:brainstorming\n");
    append(root.path(), DEVELOPER_README, "superpowers:x\n");
    let rel = ".claude-plugin/marketplace.json";
    let mut marketplace: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(root.path().join(rel)).unwrap()).unwrap();
    marketplace["plugins"][0]["dependencies"] = serde_json::json!(["superpowers@x"]);
    put(root.path(), rel, &marketplace.to_string());
    put(
        root.path(),
        "skills/long/SKILL.md",
        &format!(
            "---\nname: long\ndescription: d\n---\n{}",
            "x\n".repeat(500)
        ),
    );
    let agent = "integrations/claude-code/agents/rust-miri.md";
    let line = fs::read_to_string(root.path().join(agent))
        .unwrap()
        .lines()
        .count();
    let r = check(run, root.path(), &[]);
    assert_eq!(r.code, FAILED);
    let mut got: Vec<String> = r.err.lines().map(str::to_owned).collect();
    got.sort_unstable();
    assert_eq!(
        got,
        [
            "FAIL  .claude-plugin/marketplace.json :: forbidden dependency superpowers@x (craft is self-contained)".to_owned(),
            "FAIL  README.md :: foreign plugin ref superpowers:brainstorming (craft is self-contained)".to_owned(),
            format!("FAIL  integrations/claude-code/agents/rust-miri :: line {line}: `review` workflow named without the plugin prefix — the harness registers it only as `craft:review`"),
            format!("FAIL  {DEVELOPER_README} :: foreign plugin ref superpowers:x (craft is self-contained)"),
            "FAIL  skills/debugging/reference/x.md :: dead link → missing.md".to_owned(),
            "FAIL  skills/debugging/reference/x.md :: foreign plugin ref superpowers:executing-plans (craft is self-contained)".to_owned(),
            "FAIL  skills/deliveries.json :: skill `long` carries no delivery mark — list it under review, both or developer".to_owned(),
            "FAIL  skills/long :: SKILL.md too long (505 > 500 lines — keep the body lean, split into sub-files)".to_owned(),
        ]
    );
}

#[test]
fn a_launch_argument_the_binary_refuses_is_named_in_a_skill_file_and_an_agent() {
    let root = copy_of(&SHIPPED);
    put(
        root.path(),
        "skills/debugging/reference/x.md",
        "Run the `craft:review` workflow. Add `repo` and `intent` as usual.\n",
    );
    let agent = "integrations/claude-code/agents/rust-miri.md";
    append(
        root.path(),
        agent,
        "\nLaunch the `craft:triage-findings` workflow with `depth=light`.\n",
    );
    let line = fs::read_to_string(root.path().join(agent))
        .unwrap()
        .lines()
        .count();
    let r = check(run, root.path(), &[]);
    assert_eq!(r.code, FAILED);
    let got: Vec<&str> = r.err.lines().collect();
    assert_eq!(got.len(), 2, "{got:?}");
    assert!(got.iter().any(|l| l.starts_with(&format!(
        "FAIL  integrations/claude-code/agents/rust-miri :: line {line}: `depth` is not an argument the `craft:triage-findings` workflow takes"
    ))), "{got:?}");
    assert!(got.iter().any(|l| l.starts_with(
        "FAIL  skills/debugging/reference/x.md :: line 1: `intent` is not an argument the `craft:review` workflow takes"
    )), "{got:?}");
}

#[test]
fn an_agent_without_the_skill_tool_and_a_manifest_that_is_no_json_fail() {
    let root = dir();
    let p = root.path();
    put(
        p,
        "integrations/claude-code/.claude-plugin/plugin.json",
        "{",
    );
    put(
        p,
        "integrations/claude-code/workflows/review.js",
        "export const meta = { name: 'review' }\n",
    );
    put(
        p,
        "skills/s/SKILL.md",
        "---\nname: s\ndescription: d\n---\n",
    );
    put(
        p,
        "integrations/claude-code/agents/a.md",
        "---\nname: a\ndescription: d\ntools: Read\nmodel: opus\n---\nLoad the `s` skill for `craft:review`.\n",
    );
    super::deliveries_for(p, &["s"]);
    let r = check(run, p, &[]);
    assert_eq!(r.code, FAILED);
    let got: Vec<&str> = r.err.lines().collect();
    assert_eq!(got.len(), 3, "{}", r.err);
    assert!(got[0].contains("no plugin name"), "{}", r.err);
    assert_eq!(
        got[1],
        "FAIL  integrations/claude-code/agents/a :: names the s skill but has no Skill tool and no ${CLAUDE_PLUGIN_ROOT}/skills/s/SKILL.md path"
    );
    assert!(
        got[2]
            .starts_with("FAIL  integrations/claude-code/.claude-plugin/plugin.json :: not JSON: "),
        "{}",
        r.err
    );
}

#[test]
fn broken_lens_rubric_markers_fail_check_skills() {
    let root = super::copy_of(&super::SHIPPED);
    let p = root.path();
    put(
        p,
        "skills/rust-review/SKILL.md",
        "---\nname: rust-review\ndescription: d\n---\n# Rust Review\nno markers here\n",
    );
    let r = check(run, p, &[]);
    assert_eq!(r.code, FAILED);
    assert!(
        r.err
            .contains("FAIL  skills/rust-review :: broken lens-rubric markers:"),
        "{}",
        r.err
    );
}
