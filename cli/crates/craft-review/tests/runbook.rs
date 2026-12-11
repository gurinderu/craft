//! A changed Markdown runbook whose change touches a step — a shell block's or a numbered step's
//! command against an external system — goes to the runbook profile and its lens, under `.github/`,
//! with an upper-case name and with a `.markdown` suffix too; prose, a change beside the steps and
//! a file that cannot be read safely do not — they go to the general profile as prose (realm
//! @nick/craft, node #934) —; the last is a coverage gap that holds the verdict at Warning, never
//! Approve.

mod common;

use std::path::Path;

#[cfg(unix)]
use common::git;
use common::markdown::repo;
use common::{ids, opts, prompt_of, scout, submit};
use craft_review::step;
use serde_json::{Value, json};

const STEPS: &str = "# Recover OVN\n\nFind the leader.\n\n```sh\nkubectl -n kube-system get pods -l app=ovn-central\nkubectl -n kube-system delete pod ovn-central-0\n```\n";

#[expect(
    clippy::unwrap_used,
    reason = "a step of the tests, failing loudly like them"
)]
fn start(cwd: &Path, out: &Path) -> Value {
    step::start(&opts(cwd, out)).unwrap()
}

#[cfg(unix)]
fn report(s: &Value) -> String {
    std::fs::read_to_string(s["report"].as_str().unwrap_or_default()).unwrap_or_default()
}

#[test]
fn a_runbook_goes_to_the_runbook_lens_and_prose_beside_it_does_not() {
    let repo = repo(
        &[],
        &[
            ("docs/ovn-recovery.md", STEPS),
            ("README.md", "# Project\n\nWe run kubectl in production.\n"),
            ("tool.py", "def f():\n    return 1\n"),
        ],
    );
    let out = tempfile::tempdir().unwrap();
    // Started from a subdirectory: the files are still read from the repository's top.
    let s = start(&repo.path().join("docs"), out.path());
    assert_eq!(ids(&s), ["scout-runbook", "scout-general"], "{s}");
    let state: Value =
        serde_json::from_str(&std::fs::read_to_string(out.path().join("run/state.json")).unwrap())
            .unwrap();
    assert_eq!(
        state["context"]["prose"],
        json!(["README.md"]),
        "the general profile's prose, not its code nor the runbook: {state}"
    );
    let p = prompt_of(&s["tasks"][0]);
    assert!(
        p.contains("You are scouting a Markdown runbook diff"),
        "{p}"
    );
    assert!(p.contains("':(literal)docs/ovn-recovery.md'"), "{p}");
    assert!(!p.contains("README.md"), "prose is no runbook: {p}");
    // Its lines are counted, yet its size is its steps: its scout names it, and must (node #655).
    assert!(p.contains("Set sizeBucket"), "{p}");
    let schema: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(out.path().join("run/tasks/scout-runbook.schema.json")).unwrap(),
    )
    .unwrap();
    assert!(
        schema["required"]
            .as_array()
            .unwrap()
            .contains(&json!("sizeBucket")),
        "{schema}"
    );

    let s = submit(
        &out.path().join("run"),
        json!({"scout-runbook": scout("small", &[]), "scout-general": scout("small", &[])}),
    );
    assert_eq!(
        ids(&s).first().map(String::as_str),
        Some("lens-runbook-runbook-r1"),
        "the lens runs with no pick: {s}"
    );
    let p = prompt_of(&s["tasks"][0]);
    assert!(
        p.contains("You are the **runbook** review lens for a Markdown runbook diff"),
        "{p}"
    );
    assert!(
        p.contains("READ-ONLY: you judge the procedure, you never run it"),
        "{p}"
    );
    assert!(p.contains("SECRETS AND ACCESS"), "{p}");
}

#[test]
fn a_runbook_under_github_with_an_upper_case_name_or_a_markdown_suffix_is_a_runbook_too() {
    let repo = repo(
        &[],
        &[
            (".github/RELEASE.md", STEPS),
            ("OPS/RUNBOOK.MD", STEPS),
            ("ops/restore.markdown", STEPS),
        ],
    );
    let out = tempfile::tempdir().unwrap();
    let s = start(repo.path(), out.path());
    let p = prompt_of(&s["tasks"][0]);
    assert!(p.contains("':(literal).github/RELEASE.md'"), "{p}");
    assert!(p.contains("':(literal)OPS/RUNBOOK.MD'"), "{p}");
    assert!(p.contains("':(literal)ops/restore.markdown'"), "{p}");
}

#[test]
fn a_change_that_touches_no_step_buys_no_lens() {
    let typo = STEPS.replace("Find the leader.", "Find the leader first.");
    let prose = repo(&[("docs/ovn.md", STEPS)], &[("docs/ovn.md", &typo)]);
    let out = tempfile::tempdir().unwrap();
    let s = start(prose.path(), out.path());
    assert_eq!(ids(&s), ["scout-general"], "prose, no runbook: {s}");
    let fixed = STEPS.replace("delete pod ovn-central-0", "delete pod ovn-central-1");
    let step = repo(&[("docs/ovn.md", STEPS)], &[("docs/ovn.md", &fixed)]);
    let out = tempfile::tempdir().unwrap();
    assert_eq!(ids(&start(step.path(), out.path())), ["scout-runbook"]);
}

#[cfg(unix)]
#[test]
fn a_markdown_file_that_cannot_be_read_safely_is_named_not_dropped() {
    let linked = repo(&[], &[("CHANGELOG.md", "x\n")]);
    let d = linked.path();
    std::os::unix::fs::symlink("/etc/hostname", d.join("ops.md")).unwrap();
    git(d, &["add", "."]);
    git(d, &["commit", "-qm", "docs: link"]);
    let out = tempfile::tempdir().unwrap();
    let s = common::finish(&out.path().join("run"), start(d, out.path()));
    let r = report(&s);
    assert!(
        r.contains("ops.md could not be read (reached through a link)"),
        "{r}"
    );
    assert!(r.contains("NOT reviewed by the runbook lens"), "{r}");
    // A change whose runbook the signal could not read is no approval.
    assert_eq!(s["verdict"], json!("Warning"), "{s}");
    assert!(
        s["capped"].to_string().contains("ops.md could not be read"),
        "a coverage gap, not a degraded note: {s}"
    );
    assert!(
        !s["degraded"].to_string().contains("ops.md"),
        "not a degraded note: {s}"
    );
}
