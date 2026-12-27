use std::fs;
use std::path::Path;

use super::super::inventory::{names, plugin_name, workflow_names};
use super::super::launch::{Known, prose_pattern, prose_sites};
use super::super::scan::md_files;
use super::super::{AGENTS, Patterns, SKILLS, WORKFLOWS};

/// What this checkout ships, as the check reads it.
fn known() -> Known {
    let root = crate::root();
    let patterns = Patterns::new().unwrap();
    let agents = names(&root.join(AGENTS), ".md", true).unwrap();
    Known {
        plugin: plugin_name(&root),
        workflows: workflow_names(&root.join(WORKFLOWS), &patterns.meta_name)
            .unwrap()
            .into_iter()
            .collect(),
        agents: agents.into_iter().collect(),
    }
}

/// Every skill and agent Markdown file of this checkout, with its text.
fn prose_files() -> Vec<(String, String)> {
    let root = crate::root();
    let mut files: Vec<String> = md_files(&root.join(SKILLS))
        .unwrap()
        .into_iter()
        .map(|f| format!("{SKILLS}/{f}"))
        .collect();
    files.extend(
        md_files(&root.join(AGENTS))
            .unwrap()
            .into_iter()
            .map(|f| format!("{AGENTS}/{f}")),
    );
    files
        .into_iter()
        .map(|f| {
            let text = fs::read_to_string(root.join(Path::new(&f))).unwrap();
            (f, text)
        })
        .collect()
}

#[test]
fn each_prose_launch_name_unprefixed_alone_is_red_at_its_own_line() {
    let (re, known) = (prose_pattern().unwrap(), known());
    let mut n = 0;
    for (f, src) in prose_files() {
        let sites = prose_sites(&re, &src, &known);
        let red: Vec<String> = sites
            .iter()
            .filter(|s| s.problem.is_some())
            .map(|s| format!("{f}:{}", s.line))
            .collect();
        assert!(red.is_empty(), "{red:?}");
        for s in &sites {
            let bare = s.text.replacen("craft:", "", 1);
            let broken = format!(
                "{}{bare}{}",
                src.get(..s.start).unwrap(),
                src.get(s.end..).unwrap()
            );
            assert!(
                prose_sites(&re, &broken, &known)
                    .iter()
                    .any(|r| r.problem.is_some() && r.line == s.line),
                "{f}:{} {} broken stays green",
                s.line,
                s.text
            );
            n += 1;
        }
    }
    assert!(n >= 22, "only {n} prose sites falsified");
}

#[test]
fn only_craft_s_ids_followed_by_workflow_or_agent_count_and_another_plugin_s_prefix_is_not_ours() {
    let (re, known) = (prose_pattern().unwrap(), known());
    let lines = [
        "run the `review` workflow",
        "the `rust-miri` agent",
        "the `craft:review` workflow",
        "the `other:review` workflow",
        "the `craft-review:review` workflow",
        "the `craft-developer:review` workflow",
        "the `review` lens",
        "the `rust-testing` workflow",
        "`triage-findings`) workflows",
        "the `review`\u{A0}workflow",
        "the `review` workflowsx",
    ];
    let red: Vec<usize> = lines
        .iter()
        .map(|l| {
            prose_sites(&re, l, &known)
                .iter()
                .filter(|s| s.problem.is_some())
                .count()
        })
        .collect();
    assert_eq!(red, [1, 1, 0, 0, 0, 0, 0, 0, 1, 1, 0]);
    // Read as launch names, not passed over: which plugin carries the id is the references' check.
    let sites: Vec<usize> = lines
        .iter()
        .map(|l| prose_sites(&re, l, &known).len())
        .collect();
    assert_eq!(sites, [1, 1, 1, 0, 1, 1, 0, 0, 1, 1, 0]);
}

#[test]
fn a_site_names_its_line_span_and_problem() {
    let (re, known) = (prose_pattern().unwrap(), known());
    let text = "intro\n\nrun the `review` workflow\nand the `craft:rust-miri` agent";
    let sites = prose_sites(&re, text, &known);
    assert_eq!(sites.len(), 2);
    let first = &sites[0];
    assert_eq!(
        (
            first.line,
            text.get(first.start..first.end).unwrap(),
            first.text.as_str()
        ),
        (3, "`review`", "`review`")
    );
    assert_eq!(
        first.problem.as_deref(),
        Some(
            "`review` workflow named without the plugin prefix — the harness registers it only as `craft:review`"
        )
    );
    assert_eq!(
        (
            sites[1].line,
            sites[1].text.as_str(),
            sites[1].problem.as_deref()
        ),
        (4, "`craft:rust-miri`", None)
    );
}
