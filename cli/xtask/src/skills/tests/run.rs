//! The check as a command over a checkout: a clean copy of this one passes, each defect planted fails and names its
//! place (realm @nick/craft, #172).
#![cfg(unix)]

use std::fs::{self, OpenOptions};
use std::io::Write as _;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use super::super::run;

mod deliveries;
mod entry;
mod half_done;
mod manifests;
mod planted;
mod prefixes;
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

pub(super) const SHIPPED: [&str; 28] = [
    "skills",
    "README.md",
    "docs",
    "evals",
    "content/profiles",
    "content/prompts",
    "content/schemas",
    "cli/bin",
    "cli/crates",
    "integrations/agy",
    "integrations/codex/README.md",
    "integrations/developer",
    "integrations/opencode/README.md",
    "integrations/opencode/agents",
    "integrations/opencode/skills",
    "integrations/opencode/commands",
    "integrations/opencode/install.sh",
    "integrations/opencode/plugin/plugin-content.ts",
    "integrations/opencode/plugin/tools.ts",
    "integrations/pi",
    "integrations/claude-code/agents",
    "integrations/shared",
    "integrations/claude-code/src",
    "integrations/claude-code/workflows",
    "integrations/claude-code/.claude-plugin",
    ".claude-plugin",
    ".codex-plugin",
    ".agents/plugins",
];

/// What the delivery marks read in a scratch checkout, each skill marked review: `skills` and every skill the review's
/// own content names (`named_skills`, compiled in whatever the root), the latter laid out as skills and rubric files too, one crate
/// under each of the binary's roots, one script under each host's, one prompt template, one OpenCode agent and
/// command, the Antigravity delivery files, the docs and data read for their references, and one wrapper skill under
/// each host's `skills/`; the reference, launch
/// name and argument the scan must find in each source — of the workflow `review`, which the caller lays; and each
/// exception's file. Returns how many skills it laid out.
pub(super) fn deliveries_for(root: &Path, skills: &[&str]) -> usize {
    put(root, ".codex-plugin/plugin.json", r#"{"name": "craft"}"#);
    for rel in [
        ".claude-plugin/marketplace.json",
        ".agents/plugins/marketplace.json",
    ] {
        put(
            root,
            rel,
            &fs::read_to_string(crate::root().join(rel)).unwrap(),
        );
    }
    let named = craft_review::prompts::skills::named_skills().unwrap();
    let mut all: Vec<String> = skills.iter().map(|s| (*s).to_owned()).collect();
    for n in &named {
        if n.contains('/') {
            put(root, &format!("skills/{n}"), "rubric\n");
            continue;
        }
        let body = if craft_review::rubric_inline::MARKED_SKILLS.contains(&n.as_str()) {
            format!(
                "---\nname: {n}\ndescription: d\n---\n{}\nrubric\n{}\n",
                craft_review::rubric_inline::LENS_RUBRIC_START,
                craft_review::rubric_inline::LENS_RUBRIC_END,
            )
        } else {
            format!("---\nname: {n}\ndescription: d\n---\n")
        };
        put(root, &format!("skills/{n}/SKILL.md"), &body);
        all.push(n.clone());
    }
    all.sort();
    all.dedup();
    let listed: Vec<String> = all.iter().map(|s| format!("\"{s}\"")).collect();
    let marks = format!(
        "{{\"review\": [{}], \"both\": [], \"developer\": []}}\n",
        listed.join(", ")
    );
    put(root, "skills/deliveries.json", &marks);
    put(root, "cli/bin/craft/src/main.rs", "fn main() {}\n");
    let review = "pub const A: &str = \"craft:review\";\n";
    put(root, "cli/crates/one/src/lib.rs", review);
    for e in &super::super::exceptions::EXCEPTIONS {
        put(root, e.file, &format!("const A: &str = \"{}\";\n", e.name));
    }
    for host in super::super::deliveries::HOST_ROOTS {
        put(root, &format!("{host}/a.mjs"), "// craft:review\n");
    }
    put(
        root,
        "skills/rust-review/launch.md",
        "Run the `craft:review` workflow with `fresh=true`.\n",
    );
    put(
        root,
        "integrations/claude-code/src/review.js",
        "// craft:review\n",
    );
    put(root, "content/prompts/lens.md", "Judge as craft:review.\n");
    put(root, "integrations/opencode/agents/a.md", "An agent.\n");
    put(root, "integrations/opencode/commands/a.md", "A command.\n");
    put(root, "integrations/agy/launch.md", "Launch craft.\n");
    put(root, "integrations/agy/package.sh", "#!/bin/sh\n");
    put(root, "integrations/agy/run.sh", "#!/bin/sh\n");
    put(root, "integrations/agy/README.md", "craft.\n");
    put(root, "integrations/opencode/install.sh", "#!/bin/sh\n");
    put(root, "integrations/pi/README.md", "craft.\n");
    for doc in [
        "README.md",
        "docs/a.md",
        "integrations/codex/README.md",
        "integrations/developer/README.md",
        "integrations/opencode/README.md",
        "evals/evals.json",
        "evals/README.md",
        "content/profiles/a.json",
        "content/schemas/a.json",
        "cli/crates/craft-store/src/store-readme.md",
    ] {
        put(root, doc, "craft:review\n");
    }
    put(
        root,
        "integrations/agy/skills/craft-review/SKILL.md",
        "Set root from `$root/skills/craft-review/SKILL.md`.\n",
    );
    put(
        root,
        "integrations/opencode/skills/craft/SKILL.md",
        "Entry.\n",
    );
    put(root, "integrations/pi/skills/craft/SKILL.md", "Entry.\n");
    named.iter().filter(|n| !n.contains('/')).count()
}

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
        ["FAIL  skills/debugging/SKILL.md :: dangling craft:no-such-skill"]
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
        "docs",
        "content/schemas",
    ] {
        fs::create_dir_all(root.path().join(d)).unwrap();
    }
    let r = check(run, root.path(), &[]);
    assert_eq!(r.code, FAILED);
    // three empty directories, no manifest to name the plugin a launch must be prefixed with, no text read for its
    // references alone, no other manifest, no marks, and no name of any kind read — the only word on the empty engine
    // sources and on the texts read with the marks
    assert_eq!(
        r.err,
        "FAIL  skills/ :: no entries found — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  integrations/claude-code/agents/ :: no entries found — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  integrations/claude-code/workflows/ :: no entries found — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  integrations/claude-code/.claude-plugin/plugin.json :: no plugin name — launch names in bodies cannot be checked (this is a misconfiguration, not a pass)\n\
         FAIL  README.md :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  integrations/codex/README.md :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  integrations/developer/README.md :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  integrations/opencode/README.md :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  evals/evals.json :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  evals/README.md :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  cli/crates/craft-store/src/store-readme.md :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  docs/ :: no files found — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  content/profiles/ :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  content/schemas/ :: no files found — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  .codex-plugin/plugin.json :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  .claude-plugin/marketplace.json :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  .agents/plugins/marketplace.json :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  skills/deliveries.json :: cannot be read: No such file or directory (os error 2)\n\
         FAIL  skills/ :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  integrations/claude-code/agents/ :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  integrations/claude-code/src/ :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  content/prompts/ :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  the binary's non-test code :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  shipped host code :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  README.md :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  docs/ :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  integrations/codex/README.md :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  evals/evals.json :: no reference under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  skills/ :: no launch name under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n\
         FAIL  skills/ :: no launch argument under `craft:`, `craft-review:`, `craft-developer:` read — nothing was checked (this is a misconfiguration, not a pass)\n"
    );
    assert_eq!(
        r.out,
        "checked 0 skills, 0 agents, 0 workflows\n\n30 problem(s)\n"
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
    let laid = deliveries_for(p, &["s"]);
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
        format!(
            "checked {} skills, 1 agents, 1 workflows\n\nall clean\n",
            1 + laid
        )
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
