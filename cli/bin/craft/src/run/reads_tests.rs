use std::cell::RefCell;
use std::path::{Path, PathBuf};

use serde_json::json;

use super::super::events::Sink;
use super::super::exe::write_executable;
use super::*;

/// A package laid as OpenCode 2.4.3 caches `craft-opencode`: the Claude Code manifest of `version`
/// under `integrations/claude-code`, the skills at its top.
fn package(dir: &Path, version: &str) -> PathBuf {
    let manifest = dir.join("integrations/claude-code/.claude-plugin");
    std::fs::create_dir_all(&manifest).unwrap();
    std::fs::write(
        manifest.join("plugin.json"),
        json!({"name": "craft", "version": version}).to_string(),
    )
    .unwrap();
    std::fs::create_dir_all(dir.join("skills/review-rules")).unwrap();
    std::fs::write(dir.join("skills/review-rules/SKILL.md"), "rules").unwrap();
    dir.to_path_buf()
}

/// Claude Code's copy: a plugin root with its skills under itself.
fn claude_copy(dir: &Path) -> PathBuf {
    std::fs::create_dir_all(dir.join(".claude-plugin")).unwrap();
    std::fs::write(dir.join(".claude-plugin/plugin.json"), "{}").unwrap();
    std::fs::create_dir_all(dir.join("skills/review-rules")).unwrap();
    dir.to_path_buf()
}

/// What `opencode debug agents` 2.4.3 lists for craft's agents (observed), the package at `pkg`.
fn listed(pkg: &Path) -> serde_json::Value {
    let skills = format!("{}/skills/**", pkg.display());
    json!([
        {"id": "review-task", "permissions": [
            {"action": "external_directory", "resource": "*", "effect": "allow"}]},
        {"id": "memory-recall", "permissions": [
            {"action": "external_directory", "resource": "*", "effect": "deny"},
            {"action": "external_directory", "resource": skills, "effect": "allow"}]},
        {"id": "rust-reviewer", "permissions": [
            {"action": "edit", "resource": "*", "effect": "deny"},
            {"action": "external_directory", "resource": skills, "effect": "allow"}]},
        {"id": "build"}
    ])
}

fn rule(resource: &str, allow: bool) -> Rule {
    Rule {
        resource: resource.into(),
        allow,
    }
}

#[test]
fn only_the_own_agents_external_directory_rules_are_read() {
    let reads = reads_of(&listed(Path::new("/pkg")));
    assert_eq!(
        reads,
        Reads::from([(
            "rust-reviewer".to_owned(),
            vec![rule("/pkg/skills/**", true)]
        )])
    );
    assert!(reads_of(&json!([{"id": "rust-reviewer"}])).is_empty());
    assert!(reads_of(&json!({"id": "rust-reviewer"})).is_empty());
}

#[test]
fn a_pattern_s_star_is_any_run_of_characters_and_the_rest_itself() {
    for (pattern, name, want) in [
        ("*", "/any/thing", true),
        ("/pkg/skills/**", "/pkg/skills/a/SKILL.md", true),
        ("/pkg/skills/**", "/pkg/skillsx/a", false),
        ("/pkg/skills/**", "/other/pkg/skills/a", false),
        ("/a/*/c", "/a/b/c", true),
        ("/a/*/c", "/a/b/d", false),
        ("a*b*c", "abc", true),
        ("a*bc*c", "abc", false),
        ("exact", "exact", true),
        ("exact", "exactly", false),
    ] {
        assert_eq!(wildcard(pattern, name), want, "{pattern} ~ {name}");
    }
}

#[test]
fn the_last_matching_rule_decides_and_none_is_no_read() {
    let file = "/pkg/skills/x/SKILL.md";
    assert!(may_read(
        &[rule("*", false), rule("/pkg/skills/**", true)],
        file
    ));
    assert!(!may_read(
        &[rule("/pkg/skills/**", true), rule("*", false)],
        file
    ));
    assert!(!may_read(&[rule("/other/**", true)], file));
    assert!(!may_read(&[], file));
}

#[test]
fn opencode_s_package_of_this_version_is_the_root_its_agents_may_read() {
    let d = tempfile::tempdir().unwrap();
    let pkg = package(&d.path().join("craft-opencode"), "1.2.3");
    let reads = reads_of(&listed(&pkg));
    let delivery = pkg.join("integrations/claude-code");
    assert_eq!(package_root(&reads, "1.2.3"), Some(delivery.clone()));
    assert_eq!(package_root(&reads, "1.2.4"), None, "another release");
    // Read against that root, a task's skills lie where its agent may read them.
    assert_eq!(
        readable(
            Some(vec!["rust-reviewer".into()]),
            &reads,
            &delivery,
            &|_| {}
        ),
        Some(vec!["rust-reviewer".into()])
    );
    let denied = Reads::from([(
        "rust-reviewer".to_owned(),
        vec![
            rule(&format!("{}/skills/**", pkg.display()), true),
            rule("*", false),
        ],
    )]);
    assert_eq!(package_root(&denied, "1.2.3"), None, "a later deny wins");
    assert_eq!(package_root(&Reads::new(), "1.2.3"), None);
}

#[test]
fn an_own_agent_that_may_not_read_the_root_s_skills_is_left_out_and_said() {
    let d = tempfile::tempdir().unwrap();
    let pkg = package(&d.path().join("craft-opencode"), "1.2.3");
    let claude = claude_copy(&d.path().join("claude-cache"));
    let reads = reads_of(&listed(&pkg));
    let heard = RefCell::new(Vec::new());
    let agents = vec!["review-task".to_owned(), "rust-reviewer".to_owned()];
    let got = readable(Some(agents.clone()), &reads, &claude, &|l| {
        heard.borrow_mut().push(l.to_owned());
    });
    assert_eq!(got, Some(vec!["review-task".to_owned()]));
    let said = heard.borrow().join("\n");
    assert!(said.contains("`rust-reviewer` may not read"), "{said}");
    assert!(
        said.contains(&claude.join("skills").display().to_string()),
        "{said}"
    );
    // Its reads unknown (1.x, or a list with no permissions), the list stands as given.
    assert_eq!(
        readable(Some(agents.clone()), &Reads::new(), &claude, &|_| {}),
        Some(agents)
    );
    assert_eq!(readable(None, &reads, &claude, &|_| {}), None);
}

#[derive(clap::Parser)]
struct Cli {
    #[command(flatten)]
    run: super::super::RunArgs,
}

/// A stand-in opencode 2.4.3 listing craft's agents as its package at `pkg` grants them.
fn opencode(dir: &Path, pkg: &Path) -> PathBuf {
    let path = dir.join("opencode");
    let list = listed(pkg).to_string().replace('\'', "'\\''");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.4.3';; debug) printf '%s\\n' '{list}';; *) exit 9;; esac\n"
    );
    write_executable(&path, &script).unwrap();
    path
}

/// The host and root `review run --backend opencode` takes with `--craft-root root`.
fn ready_at(oc: &Path, root: &Path) -> (super::super::host::Host, PathBuf) {
    use clap::Parser;
    let argv = [
        "craft",
        "--backend",
        "opencode",
        "--host-bin",
        oc.to_str().unwrap(),
        "--craft-root",
        root.to_str().unwrap(),
    ];
    let cli = Cli::try_parse_from(argv).unwrap();
    let (_, host, root) = super::super::ready(
        &cli.run.host,
        (cli.run.start.craft_root.as_deref(), None),
        oc.parent().unwrap(),
        &Sink::new(false),
    )
    .unwrap();
    (host, root)
}

/// A run rooted at Claude Code's copy puts no task on an own agent that may not read it: the
/// lens runs on `review-task`, which reads anywhere; rooted at the package, it keeps its agent
/// (realm @nick/craft, node #953).
#[test]
fn a_run_rooted_outside_opencode_s_package_places_no_task_where_its_reads_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let pkg = package(&d.path().join("craft-opencode"), "1.2.3");
    let claude = claude_copy(&d.path().join("claude-cache"));
    let oc = opencode(d.path(), &pkg);
    let (host, root) = ready_at(&oc, &claude);
    assert_eq!(root, claude);
    let agents = host.agents.clone().unwrap();
    assert!(!agents.iter().any(|a| a == "rust-reviewer"), "{agents:?}");
    let task = super::super::task::Task {
        id: "t".into(),
        label: "t".into(),
        model: "opus".into(),
        prompt_file: "/p".into(),
        schema_file: "/s".into(),
        answer_file: "/a".into(),
        agent_type: Some("rust-reviewer".into()),
        consumer_agent: None,
        kind: None,
    };
    let placed = super::super::opencode::placement(&task, host.agents.as_deref(), false);
    assert_eq!(placed.agent, "review-task");
    let (host, _) = ready_at(&oc, &pkg);
    assert!(
        host.agents
            .clone()
            .unwrap()
            .iter()
            .any(|a| a == "rust-reviewer")
    );
    // Listed again in the repository the run reviews, the same agent is left out there too.
    let there = super::super::there::host_in(&host, d.path(), &claude, &|_| {}).unwrap();
    assert!(!there.agents.unwrap().iter().any(|a| a == "rust-reviewer"));
}
