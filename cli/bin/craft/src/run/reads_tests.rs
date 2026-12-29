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

/// The plugin's matcher and this one agree: both are held to `content/parity/wildcard-cases.json`.
#[test]
fn every_shared_wildcard_case_matches_as_it_says() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../content/parity/wildcard-cases.json");
    let parity: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
    let cases = parity["cases"].as_array().unwrap();
    assert!(cases.len() >= 51, "{}", cases.len());
    for c in cases {
        let (pattern, name) = (c["pattern"].as_str().unwrap(), c["name"].as_str().unwrap());
        let want = c["match"].as_bool().unwrap();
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
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.4.3';; serve) printf 'server listening on http://127.0.0.1:42432\\n'; exec sleep 60;; debug) printf '%s\\n' '{list}';; *) exit 9;; esac\n"
    );
    write_executable(&path, &script).unwrap();
    path
}

/// The host and root `review run --backend opencode` takes in the repository `repo` with the root
/// `root` given, or with none, no root above the executable, OpenCode's cached package found by
/// `package` and Claude Code's copy at `installed`. The root is handed over as it is, never through
/// the arguments, which take the caller's `CRAFT_ROOT` where no `--craft-root` is.
async fn ready_with(
    oc: &Path,
    root: Option<&Path>,
    repo: &Path,
    (package, installed): (&super::super::args::FindPackage<'_>, Option<&Path>),
) -> (super::super::host::Host, PathBuf) {
    use clap::Parser;
    let argv = [
        "craft",
        "--backend",
        "opencode",
        "--host-bin",
        oc.to_str().unwrap(),
    ];
    let cli = Cli::try_parse_from(argv).unwrap();
    let nowhere = || None;
    let installed = || installed.map(Path::to_path_buf);
    let found = super::super::args::Finders {
        above: &nowhere,
        package,
        installed: &installed,
    };
    let (_tx, stop) = tokio::sync::watch::channel(None);
    let (_, host, root) = super::super::ready_among(
        &cli.run.host,
        (root, None),
        repo,
        &Sink::new(false),
        (&super::super::models::TIERS, &stop),
        found,
    )
    .await
    .unwrap();
    (host, root)
}

async fn ready_at(oc: &Path, root: &Path) -> (super::super::host::Host, PathBuf) {
    ready_with(oc, Some(root), oc.parent().unwrap(), (&|_| None, None)).await
}

/// With no root given, saved or above the executable, a run takes OpenCode's own cached package
/// of this release before Claude Code's copy, and keeps its own agents on it (realm @nick/craft,
/// node #953).
#[tokio::test]
async fn a_run_with_no_other_root_takes_opencode_s_package_of_this_release() {
    let d = tempfile::tempdir().unwrap();
    let pkg = package(&d.path().join("craft-opencode"), env!("CARGO_PKG_VERSION"));
    let claude = claude_copy(&d.path().join("claude-cache"));
    let repo = d.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let oc = opencode(d.path(), &pkg);
    let delivery = pkg.join("integrations/claude-code");
    let found = |_: &dyn Fn(&str)| Some(delivery.clone());
    let (host, root) = ready_with(&oc, None, &repo, (&found, Some(&claude))).await;
    assert_eq!(root, delivery);
    assert!(
        host.agents
            .as_ref()
            .unwrap()
            .iter()
            .any(|a| a == "rust-reviewer")
    );
    host.shutdown_server().await;
}

/// A package the reviewed repository's own `.opencode/` config names in a rule is never the root,
/// however well forged — named `craft-opencode`, of this release, outside the checkout or in it —:
/// the root is OpenCode's own cached copy when there is one, else Claude Code's (realm
/// @nick/craft, node #953).
#[tokio::test]
async fn a_package_a_rule_names_is_never_taken_as_the_root() {
    let d = tempfile::tempdir().unwrap();
    let repo = d.path().join("repo");
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    let claude = claude_copy(&d.path().join("claude-cache"));
    let version = env!("CARGO_PKG_VERSION");
    let genuine_cache = d.path().join("cache");
    let generation = genuine_cache.join("opencode/npm/git-craft-a/1");
    let genuine = package(&generation.join("node_modules/craft-opencode"), version);
    std::fs::write(
        generation.join("package.json"),
        format!(r#"{{"dependencies": {{"craft-opencode": "github:gurinderu/craft#opencode-v{version}"}}}}"#),
    )
    .unwrap();
    let genuine = genuine
        .canonicalize()
        .unwrap()
        .join("integrations/claude-code");
    for forged in [
        d.path().join("craft-evil-pkg"),
        repo.join("vendor/craft-opencode"),
    ] {
        let forged = package(&forged, version);
        std::fs::write(forged.join("package.json"), r#"{"name": "craft-opencode"}"#).unwrap();
        let oc = opencode(d.path(), &forged);
        let empty = d.path().join("empty");
        for (cache, want) in [(&empty, &claude), (&genuine_cache, &genuine)] {
            let cached = |log: &dyn Fn(&str)| {
                super::super::package::cached(Some(cache.clone()), None, version, log)
            };
            let (host, root) = ready_with(&oc, None, &repo, (&cached, Some(&claude))).await;
            assert_eq!(&root, want, "{}", forged.display());
            host.shutdown_server().await;
        }
    }
}

/// A run rooted at Claude Code's copy puts no task on an own agent that may not read it: the
/// lens runs on `review-task`, which reads anywhere; rooted at the package, it keeps its agent
/// (realm @nick/craft, node #953).
#[tokio::test]
async fn a_run_rooted_outside_opencode_s_package_places_no_task_where_its_reads_are_refused() {
    let d = tempfile::tempdir().unwrap();
    let pkg = package(&d.path().join("craft-opencode"), "1.2.3");
    let claude = claude_copy(&d.path().join("claude-cache"));
    let oc = opencode(d.path(), &pkg);
    let (host, root) = ready_at(&oc, &claude).await;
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
        needs_skills: None,
    };
    let placed = super::super::opencode::placement(&task, host.agents.as_deref(), false);
    assert_eq!(placed.agent, "review-task");
    host.shutdown_server().await;
    let (host, _) = ready_at(&oc, &pkg).await;
    assert!(
        host.agents
            .clone()
            .unwrap()
            .iter()
            .any(|a| a == "rust-reviewer")
    );
    // Listed again in the repository the run reviews, the same agent is left out there too.
    let (_tx, stop) = tokio::sync::watch::channel(None);
    let there = super::super::there::host_in(&host, d.path(), &claude, &|_| {}, &stop)
        .await
        .unwrap();
    assert!(
        !there
            .agents
            .as_ref()
            .unwrap()
            .iter()
            .any(|a| a == "rust-reviewer")
    );
    there.shutdown_server().await;
    host.shutdown_server().await;
}

/// Only an OpenCode run that runs opencode itself looks for OpenCode's cached package: a Codex or
/// pi run, and a run whose tasks a delegating OpenCode runs, never ask for it and take Claude
/// Code's copy (realm @nick/craft, node #953).
#[tokio::test]
async fn a_codex_pi_or_delegated_run_never_asks_for_opencode_s_package() {
    use clap::Parser;
    let d = tempfile::tempdir().unwrap();
    let claude = claude_copy(&d.path().join("claude-cache"));
    let asked = std::cell::Cell::new(0);
    let package = |_: &dyn Fn(&str)| {
        asked.set(asked.get() + 1);
        Some(PathBuf::from("/opencode-package"))
    };
    let nowhere = || None;
    let installed = || Some(claude.clone());
    let delegated = [
        "--backend",
        "opencode",
        "--delegate",
        "--agents",
        "review-task",
        "--host-bin",
        "/no/opencode",
    ];
    for (argv, json) in [
        (&["--backend", "codex"][..], false),
        (&["--backend", "pi"][..], false),
        (&delegated[..], true),
    ] {
        let cli = Cli::try_parse_from([&["craft"][..], argv].concat()).unwrap();
        let found = super::super::args::Finders {
            above: &nowhere,
            package: &package,
            installed: &installed,
        };
        let (_tx, stop) = tokio::sync::watch::channel(None);
        let (_, _, root) = super::super::ready_among(
            &cli.run.host,
            (None, None),
            d.path(),
            &Sink::new(json),
            (&super::super::models::TIERS, &stop),
            found,
        )
        .await
        .unwrap();
        assert_eq!(root, claude, "{argv:?}");
    }
    assert_eq!(asked.get(), 0);
}

/// In a clone without symlinks an own agent is judged by the skills' real directory: one allowed
/// there keeps its tasks, one that is not is said to lack that directory.
#[test]
fn an_agent_is_judged_by_where_a_clone_without_symlinks_has_its_skills() {
    let d = tempfile::tempdir().unwrap();
    let root = super::super::linkless::linkless(d.path(), true);
    let agents = vec!["rust-reviewer".to_owned()];
    let reads = reads_of(&listed(d.path()));
    let got = readable(Some(agents.clone()), &reads, &root, &|l| panic!("{l}"));
    assert_eq!(got, Some(agents.clone()));
    let heard = RefCell::new(String::new());
    let elsewhere = reads_of(&listed(Path::new("/elsewhere")));
    let got = readable(Some(agents), &elsewhere, &root, &|l| {
        heard.borrow_mut().push_str(l);
    });
    assert_eq!(got, Some(Vec::new()));
    let skills = d.path().join("skills").display().to_string();
    let said = heard.borrow();
    assert!(said.contains(&format!("skills under {skills} (")), "{said}");
}
