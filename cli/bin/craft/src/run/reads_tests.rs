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
    std::fs::write(dir.join("package.json"), r#"{"name": "craft-opencode"}"#).unwrap();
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
fn only_craft_s_own_agents_and_the_recall_s_external_directory_rules_are_read() {
    let reads = reads_of(&listed(Path::new("/pkg")));
    assert_eq!(
        reads,
        Reads::from([
            (
                "memory-recall".to_owned(),
                vec![rule("*", false), rule("/pkg/skills/**", true)]
            ),
            (
                "rust-reviewer".to_owned(),
                vec![rule("/pkg/skills/**", true)]
            ),
        ])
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
    let repo = d.path().join("repo");
    assert_eq!(package_root(&reads, "1.2.3", &repo), Some(delivery.clone()));
    assert_eq!(
        package_root(&reads, "1.2.4", &repo),
        None,
        "another release"
    );
    // A user's own `rust-reviewer` carries no such rule; the recall's still names the package.
    let recall = Reads::from([("memory-recall".to_owned(), reads["memory-recall"].clone())]);
    assert_eq!(
        package_root(&recall, "1.2.3", &repo),
        Some(delivery.clone())
    );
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
    assert_eq!(package_root(&denied, "1.2.3", &repo), Some(delivery));
    assert_eq!(package_root(&Reads::new(), "1.2.3", &repo), None);
}

/// A rule the reviewed repository's own `.opencode/` config wrote names no root: not a directory
/// inside that repository, nor one that is not craft's OpenCode package.
#[test]
fn no_directory_inside_the_repository_or_outside_the_package_is_taken_as_root() {
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("repo");
    let planted = package(&repo.join("vendor/craft"), "1.2.3");
    assert_eq!(
        package_root(&reads_of(&listed(&planted)), "1.2.3", &repo),
        None
    );
    let other = package(&d.path().join("other"), "1.2.3");
    std::fs::write(other.join("package.json"), r#"{"name": "not-craft"}"#).unwrap();
    assert_eq!(
        package_root(&reads_of(&listed(&other)), "1.2.3", &repo),
        None
    );
    let relative = Reads::from([(
        "rust-reviewer".to_owned(),
        vec![rule("craft-opencode/skills/**", true)],
    )]);
    assert_eq!(package_root(&relative, "1.2.3", &repo), None);
}

/// The repository is the one holding the directory the run starts in, and a path into it through a
/// link outside is still inside it.
#[cfg(unix)]
#[test]
fn the_repository_is_bounded_at_its_top_and_through_links() {
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("repo");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::create_dir_all(repo.join("sub")).unwrap();
    let planted = package(&repo.join("vendor/craft"), "1.2.3");
    let from_sub = reads_of(&listed(&planted));
    assert_eq!(package_root(&from_sub, "1.2.3", &repo.join("sub")), None);
    let link = d.path().join("link");
    std::os::unix::fs::symlink(&planted, &link).unwrap();
    let linked = reads_of(&listed(&link));
    assert_eq!(package_root(&linked, "1.2.3", &repo.join("sub")), None);
    let real = package(&d.path().join("craft-opencode"), "1.2.3");
    assert_eq!(
        package_root(&reads_of(&listed(&real)), "1.2.3", &repo.join("sub")),
        Some(real.join("integrations/claude-code"))
    );
}

/// A manifest that is no small regular file is not read: a FIFO would hang the run, a huge file
/// exhaust it.
#[cfg(unix)]
#[test]
fn a_manifest_that_is_no_small_regular_file_is_not_read() {
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("repo");
    let fifo = package(&d.path().join("fifo"), "1.2.3");
    std::fs::remove_file(fifo.join("package.json")).unwrap();
    nix::unistd::mkfifo(&fifo.join("package.json"), nix::sys::stat::Mode::S_IRWXU).unwrap();
    assert_eq!(
        package_root(&reads_of(&listed(&fifo)), "1.2.3", &repo),
        None
    );
    let huge = package(&d.path().join("huge"), "1.2.3");
    let padded = format!(
        r#"{{"name": "craft-opencode", "pad": "{}"}}"#,
        " ".repeat(70_000)
    );
    std::fs::write(huge.join("package.json"), padded).unwrap();
    assert_eq!(
        package_root(&reads_of(&listed(&huge)), "1.2.3", &repo),
        None
    );
    // A manifest of a few KiB is read whole: the release's own `plugin.json` is over one.
    let sized = package(&d.path().join("sized"), "1.2.3");
    let padded = format!(
        r#"{{"name": "craft-opencode", "pad": "{}"}}"#,
        " ".repeat(8_000)
    );
    std::fs::write(sized.join("package.json"), padded).unwrap();
    assert_eq!(
        package_root(&reads_of(&listed(&sized)), "1.2.3", &repo),
        Some(sized.join("integrations/claude-code"))
    );
}

#[test]
fn an_own_agent_that_may_not_read_the_root_s_skills_is_left_out_and_said() {
    let d = tempfile::tempdir().unwrap();
    let pkg = package(&d.path().join("craft-opencode"), "1.2.3");
    let claude = claude_copy(&d.path().join("claude-cache"));
    let reads = reads_of(&listed(&pkg));
    let heard = RefCell::new(Vec::new());
    let agents = vec![
        "memory-recall".to_owned(),
        "review-task".to_owned(),
        "rust-reviewer".to_owned(),
    ];
    let got = readable(Some(agents.clone()), &reads, &claude, &|l| {
        heard.borrow_mut().push(l.to_owned());
    });
    // The recall names no skill file (node #951): its agent stays whatever it may read.
    assert_eq!(
        got,
        Some(vec!["memory-recall".to_owned(), "review-task".to_owned()])
    );
    let said = heard.borrow().join("\n");
    assert!(said.contains("`rust-reviewer` may not read"), "{said}");
    assert!(!said.contains("memory-recall"), "{said}");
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

/// The host and root `review run --backend opencode` takes with `--craft-root root`, or with none
/// and no root above the executable or in Claude Code's cache, in the repository `repo`.
fn ready_in(oc: &Path, root: Option<&Path>, repo: &Path) -> (super::super::host::Host, PathBuf) {
    use clap::Parser;
    let mut argv = vec![
        "craft",
        "--backend",
        "opencode",
        "--host-bin",
        oc.to_str().unwrap(),
    ];
    if let Some(r) = root {
        argv.extend(["--craft-root", r.to_str().unwrap()]);
    }
    let cli = Cli::try_parse_from(argv).unwrap();
    let nowhere = || None;
    let (_, host, root) = super::super::ready_among(
        &cli.run.host,
        (cli.run.start.craft_root.as_deref(), None),
        repo,
        &Sink::new(false),
        (&nowhere, &nowhere),
    )
    .unwrap();
    (host, root)
}

fn ready_at(oc: &Path, root: &Path) -> (super::super::host::Host, PathBuf) {
    ready_in(oc, Some(root), oc.parent().unwrap())
}

/// With no root given, saved or found elsewhere, a run takes OpenCode's own package of this
/// release, and keeps its own agents on it (realm @nick/craft, node #953).
#[test]
fn a_run_with_no_other_root_takes_opencode_s_package_of_this_release() {
    let d = tempfile::tempdir().unwrap();
    let pkg = package(&d.path().join("craft-opencode"), env!("CARGO_PKG_VERSION"));
    let repo = d.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let oc = opencode(d.path(), &pkg);
    let (host, root) = ready_in(&oc, None, &repo);
    assert_eq!(root, pkg.join("integrations/claude-code"));
    assert!(host.agents.unwrap().iter().any(|a| a == "rust-reviewer"));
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
