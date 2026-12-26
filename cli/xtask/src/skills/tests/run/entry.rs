//! The entry skill's bodies held to the switch, and a host whose routes cannot be read, each defect planted in a
//! clean copy and named at its place.
#![cfg(unix)]

use std::fs;

use super::super::super::run;
use super::{SHIPPED, append, copy_of};
use crate::cli::FAILED;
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
    assert_eq!(got.len(), 6, "{}", r.err);
    assert_eq!(
        got[0],
        "FAIL  integrations/opencode/skills/ :: no files found — nothing was checked (this is a misconfiguration, not a pass)"
    );
    assert!(
        got[1].starts_with("FAIL  integrations/opencode/skills/craft/SKILL.md :: cannot be read: "),
        "{}",
        r.err
    );
    // A foreign reference once each: the skill walk reads the body beside the switch, the entry check the other.
    assert_eq!(
        got[2..],
        [
            "FAIL  integrations/pi/skills/craft/SKILL.md :: foreign plugin ref superpowers:brainstorming (craft is self-contained)",
            "FAIL  integrations/pi/skills/craft/SKILL.md :: frontmatter differs from skills/craft/SKILL.md's — every host must load the entry skill by the same name and description",
            "FAIL  skills/craft/codex.md :: dangling craft:no-such-skill",
            "FAIL  skills/craft/codex.md :: foreign plugin ref superpowers:brainstorming (craft is self-contained)",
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
    assert_eq!(got.len(), 4, "{}", r.err);
    assert!(
        got[0].starts_with("FAIL  integrations/pi/pi-extension.mjs :: cannot be read: "),
        "{}",
        r.err
    );
    for (line, tool) in got[1..]
        .iter()
        .zip(["craft_audit", "craft_review", "craft_triage"])
    {
        assert_eq!(
            *line,
            format!(
                "FAIL  integrations/pi/skills/craft/SKILL.md :: routes to the tool `{tool}`, which integrations/pi/pi-extension.mjs does not register"
            )
        );
    }
}
