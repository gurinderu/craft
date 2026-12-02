//! The check as a command over a checkout: a clean copy of this one passes, each defect planted fails and names its
//! place (realm @nick/craft, #172).
#![cfg(unix)]

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use super::super::run;

mod entry;
mod planted;
mod routes;
use crate::cli::{FAILED, PASSED, USAGE};
use crate::scratch::{Ran, dir, put, run as check};

/// A scratch checkout holding a copy of each of this checkout's `dirs`.
pub(super) fn copy_of(dirs: &[&str]) -> TempDir {
    let root = dir();
    for d in dirs {
        let to = root.path().join(d);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        let copied = Command::new("cp")
            .arg("-R")
            .arg(crate::root().join(d))
            .arg(&to)
            .status()
            .unwrap();
        assert!(copied.success(), "cp {d}");
    }
    root
}

pub(super) const SHIPPED: [&str; 11] = [
    "skills",
    "integrations/opencode/skills",
    "integrations/opencode/commands",
    "integrations/opencode/plugin/tools.ts",
    "integrations/pi/skills",
    "integrations/pi/pi-extension.mjs",
    "integrations/claude-code/agents",
    "integrations/claude-code/src",
    "integrations/claude-code/workflows",
    "integrations/claude-code/.claude-plugin",
    ".claude-plugin",
];

pub(super) fn append(root: &Path, rel: &str, text: &str) {
    let mut f = OpenOptions::new()
        .append(true)
        .open(root.join(rel))
        .unwrap();
    f.write_all(text.as_bytes()).unwrap();
}

fn lines_with<'a>(r: &'a Ran, needle: &str) -> Vec<&'a str> {
    r.err.lines().filter(|l| l.contains(needle)).collect()
}

#[test]
fn a_clean_copy_passes_and_a_dangling_ref_fails_naming_its_skill_or_engine() {
    let root = copy_of(&SHIPPED);
    let clean = check(run, root.path(), &[]);
    assert_eq!((clean.code, clean.err.as_str()), (PASSED, ""));
    assert!(clean.out.ends_with("\n\nall clean\n"), "{}", clean.out);
    append(
        root.path(),
        "skills/debugging/SKILL.md",
        "\nSee craft:no-such-skill.\n",
    );
    let r = check(run, root.path(), &[]);
    assert_eq!(r.code, FAILED);
    assert_eq!(
        lines_with(&r, "no-such-skill"),
        ["FAIL  skills/debugging :: dangling craft:no-such-skill"]
    );
    assert!(r.out.ends_with("\n\n1 problem(s)\n"), "{}", r.out);
    let engine = "integrations/claude-code/src/review.js";
    append(root.path(), engine, "\n// See craft:no-such-engine.\n");
    let authored = check(run, root.path(), &[]);
    assert_eq!(
        lines_with(&authored, "no-such-engine"),
        [format!("FAIL  {engine} :: dangling craft:no-such-engine")]
    );
}

#[test]
fn directories_that_yield_nothing_fail_as_a_misconfiguration() {
    let root = dir();
    for d in [
        "skills",
        "integrations/claude-code/agents",
        "integrations/claude-code/src",
        "integrations/claude-code/workflows",
    ] {
        fs::create_dir_all(root.path().join(d)).unwrap();
    }
    let r = check(run, root.path(), &[]);
    assert_eq!(r.code, FAILED);
    // three empty directories, and no manifest to name the plugin a launch must be prefixed with
    assert_eq!(
        r.err,
        "FAIL  skills/ :: no entries found — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  integrations/claude-code/agents/ :: no entries found — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  integrations/claude-code/workflows/ :: no entries found — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  integrations/claude-code/.claude-plugin/plugin.json :: no plugin name — launch names in bodies cannot be checked (this is a misconfiguration, not a pass)\n"
    );
    assert_eq!(
        r.out,
        "checked 0 skills, 0 agents, 0 workflows\n\n4 problem(s)\n"
    );
    let gone = check(run, &root.path().join("nowhere"), &[]);
    assert_eq!(gone.code, FAILED);
    assert!(
        gone.err.starts_with("FAIL  skills/ :: cannot be read: "),
        "{}",
        gone.err
    );
}

#[test]
fn a_bare_launch_name_in_a_skill_body_and_in_an_agent_fails_and_passes_once_prefixed() {
    let root = dir();
    let p = root.path();
    put(
        p,
        "integrations/claude-code/.claude-plugin/plugin.json",
        r#"{"name": "craft", "version": "1.0.0"}"#,
    );
    put(
        p,
        "integrations/claude-code/workflows/review.js",
        "export const meta = { name: 'review' }\n",
    );
    put(
        p,
        "skills/s/SKILL.md",
        "---\nname: s\ndescription: d\n---\nRun the `review` workflow.\n",
    );
    put(
        p,
        "integrations/claude-code/agents/a.md",
        "---\nname: a\ndescription: d\ntools: [\"Read\"]\nmodel: opus\n---\nThe `a` agent.\n",
    );
    let red = check(run, p, &[]);
    assert_eq!(red.code, FAILED);
    assert!(
        red.err
            .lines()
            .any(|l| l.contains("skills/s/SKILL.md") && l.contains("craft:review")),
        "{}",
        red.err
    );
    assert!(
        red.err
            .lines()
            .any(|l| l.contains("integrations/claude-code/agents/a") && l.contains("craft:a")),
        "{}",
        red.err
    );
    put(
        p,
        "skills/s/SKILL.md",
        "---\nname: s\ndescription: d\n---\nRun the `craft:review` workflow.\n",
    );
    put(
        p,
        "integrations/claude-code/agents/a.md",
        "---\nname: a\ndescription: d\ntools: [\"Read\"]\nmodel: opus\n---\nThe `craft:a` agent.\n",
    );
    let green = check(run, p, &[]);
    assert_eq!((green.code, green.err.as_str()), (PASSED, ""));
    assert_eq!(
        green.out,
        "checked 1 skills, 1 agents, 1 workflows\n\nall clean\n"
    );
}

#[test]
fn it_takes_no_arguments() {
    assert_eq!(check(run, &crate::root(), &["x"]).code, USAGE);
}

#[test]
fn the_repository_s_own_skills_and_agents_hold_together() {
    let r = check(run, &crate::root(), &[]);
    assert_eq!((r.code, r.err.as_str()), (PASSED, ""));
}
