use std::path::{Path, PathBuf};

use super::super::exe::write_executable;
use super::*;

fn task(agent: Option<&str>, consumer: Option<&str>) -> Task {
    Task {
        id: "t".into(),
        label: "t".into(),
        model: "opus".into(),
        prompt_file: PathBuf::from("/p"),
        schema_file: PathBuf::from("/s"),
        answer_file: PathBuf::from("/a"),
        agent_type: agent.map(str::to_owned),
        consumer_agent: consumer.map(str::to_owned),
        kind: None,
    }
}

#[test]
fn a_task_runs_on_its_own_agent_when_listed_else_on_review_task() {
    let both = ["review-task".to_owned(), "rust-reviewer".to_owned()];
    let own = placement(&task(Some("rust-reviewer"), None), Some(&both), false);
    assert_eq!(
        (own.agent.as_str(), own.own, own.degraded),
        ("rust-reviewer", true, None)
    );
    let unknown = placement(&task(Some("rust-reviewer"), None), None, false);
    assert!(unknown.own);
    let lacking = placement(&task(Some("rust-reviewer"), None), Some(&both[..1]), false);
    assert_eq!(
        (
            lacking.agent.as_str(),
            lacking.own,
            lacking.degraded.as_deref()
        ),
        ("review-task", false, Some("rust-reviewer"))
    );
    let other = placement(&task(Some("nix-reviewer"), None), Some(&both), false);
    assert_eq!(
        (other.agent.as_str(), other.degraded),
        ("review-task", None)
    );
    let consumer = placement(
        &task(Some("rust-reviewer"), Some("mine")),
        Some(&both),
        false,
    );
    assert_eq!(
        (consumer.agent.as_str(), consumer.degraded),
        ("review-task", None)
    );
}

#[test]
fn the_major_version_is_read_from_either_lines_words() {
    assert_eq!(major_of("opencode v2.2.7\n"), Some(2));
    assert_eq!(major_of("1.19.5"), Some(1));
    assert_eq!(major_of("opencode"), None);
}

/// A stand-in opencode that says `version` and lists `agents` (a JSON array of ids).
fn fake(dir: &Path, version: &str, agents: &str) -> PathBuf {
    let path = dir.join("opencode");
    let list = agents
        .split(',')
        .filter(|a| !a.is_empty())
        .map(|a| format!(r#"{{"id":"{a}","hidden":true}}"#))
        .collect::<Vec<_>>()
        .join(",");
    let names = agents
        .split(',')
        .filter(|a| !a.is_empty())
        .map(|a| {
            let mode = if a.starts_with("rust-") {
                "subagent"
            } else {
                "all"
            };
            format!("{a} ({mode})\n  [\n  {{\"permission\": \"*\"}}\n  ]")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in --version) echo '{version}';; debug) echo '[{list}]';; agent) printf '%s\\n' '{names}';; *) exit 9;; esac\n"
    );
    write_executable(&path, &script).unwrap();
    path
}

#[test]
fn a_2x_opencode_with_review_task_is_ready_and_its_agents_read() {
    let dir = tempfile::tempdir().unwrap();
    let oc = fake(
        dir.path(),
        "opencode v2.2.7",
        "build,review-task,rust-reviewer",
    );
    let mut got = preflight(&oc, dir.path(), &|_| {}).unwrap();
    assert!(!got.version.is_empty(), "what --version said is kept");
    got.version = String::new();
    assert_eq!(
        got,
        Ready {
            agents: Some(vec![
                "build".into(),
                "review-task".into(),
                "rust-reviewer".into()
            ]),
            models: Some(
                ["build", "review-task", "rust-reviewer"]
                    .into_iter()
                    .map(|a| (a.to_owned(), None))
                    .collect()
            ),
            ..Ready::default()
        }
    );
}

#[test]
fn a_2x_list_names_each_agent_s_own_model_as_it_resolves_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    // As 2.5.1 lists an agent configured with a `model` of its own (observed), and one naming it
    // as a string.
    let list = r#"[{"id":"build","model":{"id":"claude-sonnet-5-5","providerID":"meridian"}},
        {"id":"review-task"},{"id":"rust-reviewer","model":"p/r"},{"model":"no/id"},
        {"id":"odd","model":{"provider":"p","modelID":"x"}},{"id":"blank","model":""}]"#;
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.5.1';; debug) cat <<'EOF'\n{list}\nEOF\n;; *) exit 9;; esac\n"
    );
    write_executable(&path, &script).unwrap();
    let got = preflight(&path, dir.path(), &|_| {}).unwrap();
    let want: crate::run::identity::AgentModels = [
        ("build", Some("meridian/claude-sonnet-5-5")),
        ("review-task", None),
        ("rust-reviewer", Some("p/r")),
    ]
    .into_iter()
    .map(|(a, m)| (a.to_owned(), m.map(str::to_owned)))
    .collect();
    assert_eq!(got.models, Some(want));
    let one = fake(dir.path(), "1.19.5", "build,review-task");
    assert_eq!(
        preflight(&one, dir.path(), &|_| {}).unwrap().models,
        None,
        "1.x names none"
    );
}

#[test]
fn a_1x_opencode_lists_its_runnable_agents_from_agent_list() {
    let dir = tempfile::tempdir().unwrap();
    let oc = fake(dir.path(), "1.19.5", "build,review-task,rust-reviewer");
    let mut got = preflight(&oc, dir.path(), &|_| {}).unwrap();
    assert!(!got.version.is_empty(), "what --version said is kept");
    got.version = String::new();
    assert_eq!(
        got,
        Ready {
            agents: Some(vec!["build".into(), "review-task".into()]),
            ..Ready::default()
        }
    );
}

#[test]
fn an_opencode_without_review_task_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let old = fake(dir.path(), "1.19.5", "build");
    let why = preflight(&old, dir.path(), &|_| {}).unwrap_err();
    assert!(
        why.contains("rerun integrations/opencode/install.sh"),
        "{why}"
    );
    let bare = fake(dir.path(), "opencode v2.2.7", "build");
    let why = preflight(&bare, dir.path(), &|_| {}).unwrap_err();
    assert!(
        why.contains("rerun integrations/opencode/install.sh"),
        "{why}"
    );
    let package = format!(
        "opencode plugin add git+https://github.com/gurinderu/craft#opencode-v{}",
        env!("CARGO_PKG_VERSION")
    );
    assert!(why.contains(&package), "{why}");
}

#[test]
fn an_unreadable_agent_list_is_said_and_no_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    write_executable(
        &path,
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.2.7';; *) echo down >&2; exit 1;; esac\n",
    )
    .unwrap();
    let heard = std::cell::RefCell::new(Vec::new());
    let got = preflight(&path, dir.path(), &|l| {
        heard.borrow_mut().push(l.to_owned());
    })
    .unwrap();
    assert_eq!(got.agents, None);
    assert!(heard.borrow()[0].contains("down"), "{:?}", heard.borrow());
}

#[test]
fn an_unreadable_agent_list_on_1x_runs_every_task_on_review_task() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    write_executable(
        &path,
        "#!/bin/sh\ncase \"$1\" in --version) echo '1.19.5';; *) echo down >&2; exit 1;; esac\n",
    )
    .unwrap();
    let got = preflight(&path, dir.path(), &|_| {}).unwrap();
    assert_eq!(
        got,
        Ready {
            agents: Some(vec![TASK_AGENT.to_owned()]),
            version: "1.19.5\n".into(),
            ..Ready::default()
        }
    );
    let list = got.agents.unwrap_or_default();
    let placed = placement(&task(Some("rust-reviewer"), None), Some(&list), false);
    assert_eq!(placed.agent, TASK_AGENT, "never the subagent itself");
    assert_eq!(placed.degraded.as_deref(), Some("rust-reviewer"));
}

/// What opencode wrote on stderr when a command it was asked failed reaches the run's log plain:
/// no escape, one line (realm @nick/craft, node #858).
#[test]
fn what_a_failed_opencode_command_wrote_is_said_plain() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    write_executable(
        &path,
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.2.7';; *) printf '\\033]0;pwned\\007agents\\033[2J\\r\\n  down\\n' >&2; exit 1;; esac\n",
    )
    .unwrap();
    let heard = std::cell::RefCell::new(Vec::new());
    preflight(&path, dir.path(), &|l| {
        heard.borrow_mut().push(l.to_owned());
    })
    .unwrap();
    let line = heard.borrow()[0].clone();
    assert!(line.contains("failed: agents down"), "{line:?}");
    assert!(
        !line.contains('\u{1b}') && !line.contains('\u{7}'),
        "{line:?}"
    );
}

/// A 2.x list that is not JSON is unread, never taken for 1.x's lines (realm @nick/craft, node #953).
#[test]
fn a_2x_list_that_is_not_json_is_not_read_as_1x_lines() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    write_executable(
        &path,
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.4.3';; *) printf 'review-task (all)\\nrust-reviewer (primary)\\n';; esac\n",
    )
    .unwrap();
    assert_eq!(
        preflight(&path, dir.path(), &|_| {}).unwrap(),
        Ready {
            version: "opencode v2.4.3\n".into(),
            ..Ready::default()
        }
    );
}
