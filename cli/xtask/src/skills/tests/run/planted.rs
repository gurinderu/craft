//! Each kind of defect planted in a checkout, named at its place.
#![cfg(unix)]

use std::fs;

use super::super::super::run;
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
    put(root.path(), "README.md", "superpowers:brainstorming\n");
    put(
        root.path(),
        ".claude-plugin/marketplace.json",
        r#"{"plugins": [{"dependencies": ["superpowers@x"]}]}"#,
    );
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
            "FAIL  skills/debugging/reference/x.md :: dead link → missing.md".to_owned(),
            "FAIL  skills/debugging/reference/x.md :: foreign plugin ref superpowers:executing-plans (craft is self-contained)".to_owned(),
            "FAIL  skills/long :: SKILL.md too long (505 > 500 lines — keep the body lean, split into sub-files)".to_owned(),
        ]
    );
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
        "---\nname: a\ndescription: d\ntools: Read\nmodel: opus\n---\nLoad the `s` skill.\n",
    );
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
