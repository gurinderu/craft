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
        needs_skills: None,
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

/// A stand-in opencode that says `version`, serves on loopback when 2.x, and lists `agents`.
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
        "#!/bin/sh\ncase \"$1\" in --version) echo '{version}';; serve) printf 'server listening on http://127.0.0.1:42433\\n'; exec sleep 60;; debug) echo '[{list}]';; agent) printf '%s\\n' '{names}';; *) exit 9;; esac\n"
    );
    write_executable(&path, &script).unwrap();
    path
}

async fn run_preflight(oc: &Path, dir: &Path, log: &dyn Fn(&str)) -> Result<Ready, String> {
    let version = version_of(oc, dir).await?;
    let (_tx, stop) = tokio::sync::watch::channel(None);
    preflight(oc, &version, dir, dir, log, &stop)
        .await
        .map_err(|e| match e {
            super::super::ReadyError::Refused(why) => why,
            super::super::ReadyError::Signalled(code) => format!("signalled {code}"),
        })
}

#[tokio::test]
async fn a_2x_opencode_with_review_task_is_ready_and_its_agents_read() {
    let dir = tempfile::tempdir().unwrap();
    let oc = fake(
        dir.path(),
        "opencode v2.2.7",
        "build,review-task,rust-reviewer",
    );
    let got = run_preflight(&oc, dir.path(), &|_| {}).await.unwrap();
    assert!(!got.version.is_empty(), "what --version said is kept");
    assert!(got.server.is_some(), "2.x starts its own ephemeral server");
    assert_eq!(
        got.agents,
        Some(vec![
            "build".into(),
            "review-task".into(),
            "rust-reviewer".into()
        ])
    );
    assert_eq!(got.reads, Reads::default());
    if let Some(s) = &got.server {
        s.shutdown().await;
    }
}

#[test]
fn a_2x_list_names_each_agent_s_own_model_as_it_resolves_it() {
    // As 2.5.1 lists an agent configured with a `model` of its own (observed), and one naming it
    // as a string.
    let list = r#"[{"id":"build","model":{"id":"claude-sonnet-5-5","providerID":"meridian"}},
        {"id":"review-task"},{"id":"rust-reviewer","model":"p/r"},{"model":"no/id"},
        {"id":"odd","model":{"provider":"p","modelID":"x"}},{"id":"blank","model":""}]"#;
    let want: crate::run::identity::AgentModels = [
        ("build", Some("meridian/claude-sonnet-5-5")),
        ("review-task", None),
        ("rust-reviewer", Some("p/r")),
    ]
    .into_iter()
    .map(|(a, m)| (a.to_owned(), m.map(str::to_owned)))
    .collect();
    assert_eq!(super::models_in(list), Some(want));
    assert_eq!(
        super::models_in("review-task (all)"),
        None,
        "no JSON, no list"
    );
}

#[tokio::test]
async fn a_1x_opencode_lists_its_runnable_agents_from_agent_list() {
    let dir = tempfile::tempdir().unwrap();
    let oc = fake(dir.path(), "1.19.5", "build,review-task,rust-reviewer");
    let got = run_preflight(&oc, dir.path(), &|_| {}).await.unwrap();
    assert!(!got.version.is_empty(), "what --version said is kept");
    assert!(got.server.is_none(), "1.x starts no ephemeral server");
    assert_eq!(got.agents, Some(vec!["build".into(), "review-task".into()]));
    assert_eq!(got.reads, Reads::default());
}

#[tokio::test]
async fn an_opencode_without_review_task_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let old = fake(dir.path(), "1.19.5", "build");
    let why = run_preflight(&old, dir.path(), &|_| {}).await.unwrap_err();
    assert!(
        why.contains("rerun integrations/opencode/install.sh"),
        "{why}"
    );
    let bare = fake(dir.path(), "opencode v2.2.7", "build");
    let why = run_preflight(&bare, dir.path(), &|_| {}).await.unwrap_err();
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

#[tokio::test]
async fn an_unreadable_agent_list_is_said_and_no_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    write_executable(
        &path,
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.2.7';; serve) printf 'server listening on http://127.0.0.1:42434\\n'; exec sleep 60;; *) echo down >&2; exit 1;; esac\n",
    )
    .unwrap();
    let heard = std::cell::RefCell::new(Vec::new());
    let got = run_preflight(&path, dir.path(), &|l| {
        heard.borrow_mut().push(l.to_owned());
    })
    .await
    .unwrap();
    assert_eq!(got.agents, None);
    assert!(heard.borrow()[0].contains("down"), "{:?}", heard.borrow());
    if let Some(s) = &got.server {
        s.shutdown().await;
    }
}

#[tokio::test]
async fn an_unreadable_agent_list_on_1x_runs_every_task_on_review_task() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    write_executable(
        &path,
        "#!/bin/sh\ncase \"$1\" in --version) echo '1.19.5';; *) echo down >&2; exit 1;; esac\n",
    )
    .unwrap();
    let got = run_preflight(&path, dir.path(), &|_| {}).await.unwrap();
    assert_eq!(got.agents, Some(vec![TASK_AGENT.to_owned()]));
    assert_eq!(got.version, "1.19.5\n");
    assert!(got.server.is_none());
    let list = got.agents.unwrap_or_default();
    let placed = placement(&task(Some("rust-reviewer"), None), Some(&list), false);
    assert_eq!(placed.agent, TASK_AGENT, "never the subagent itself");
    assert_eq!(placed.degraded.as_deref(), Some("rust-reviewer"));
}

/// What opencode wrote on stderr when a command it was asked failed reaches the run's log plain:
/// no escape, one line (realm @nick/craft, node #858).
#[tokio::test]
async fn what_a_failed_opencode_command_wrote_is_said_plain() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    write_executable(
        &path,
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.2.7';; serve) printf 'server listening on http://127.0.0.1:42435\\n'; exec sleep 60;; *) printf '\\033]0;pwned\\007agents\\033[2J\\r\\n  down\\n' >&2; exit 1;; esac\n",
    )
    .unwrap();
    let heard = std::cell::RefCell::new(Vec::new());
    let got = run_preflight(&path, dir.path(), &|l| {
        heard.borrow_mut().push(l.to_owned());
    })
    .await
    .unwrap();
    let line = heard.borrow()[0].clone();
    assert!(line.contains("failed: agents down"), "{line:?}");
    assert!(
        !line.contains('\u{1b}') && !line.contains('\u{7}'),
        "{line:?}"
    );
    if let Some(s) = &got.server {
        s.shutdown().await;
    }
}

/// A 2.x list that is not JSON is unread, never taken for 1.x's lines (realm @nick/craft, node #953).
#[tokio::test]
async fn a_2x_list_that_is_not_json_is_not_read_as_1x_lines() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    write_executable(
        &path,
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.4.3';; serve) printf 'server listening on http://127.0.0.1:42436\\n'; exec sleep 60;; *) printf 'review-task (all)\\nrust-reviewer (primary)\\n';; esac\n",
    )
    .unwrap();
    let got = run_preflight(&path, dir.path(), &|_| {}).await.unwrap();
    assert_eq!(got.version, "opencode v2.4.3\n");
    assert_eq!(got.agents, None);
    assert_eq!(got.reads, Reads::default());
    if let Some(s) = &got.server {
        s.shutdown().await;
    }
}

/// On OpenCode 2.x, a server that crashes on startup refuses the run with its stderr instead of
/// falling back to the user's background service (realm @nick/craft, nodes #1020, #1049).
#[tokio::test]
async fn a_2x_opencode_whose_server_crashes_refuses_without_fallback() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("opencode");
    write_executable(
        &path,
        "#!/bin/sh\ncase \"$1\" in --version) echo 'opencode v2.6.3';; serve) echo 'port bind failed' >&2; exit 2;; *) echo 'should never run' > fallback.txt; exit 9;; esac\n",
    )
    .unwrap();
    let why = run_preflight(&path, dir.path(), &|_| {}).await.unwrap_err();
    assert!(why.contains("port bind failed"), "{why}");
    assert!(
        !dir.path().join("fallback.txt").exists(),
        "must never fall back to running debug agents without our own server"
    );
}

#[cfg(unix)]
#[tokio::test]
async fn preflight_aborts_and_shuts_down_server_when_stopped_during_debug_agents() {
    let _turn = crate::run::drive_tests::SETTLING.lock().await;
    let dir = tempfile::tempdir().unwrap();
    let serve_pid_file = dir.path().join("serve.pid");
    let debug_started = dir.path().join("debug.started");
    let path = dir.path().join("opencode");
    let script = format!(
        "#!/bin/sh\ncase \"$1\" in\n  --version) echo 'opencode v2.6.3';;\n  serve) echo $$ > '{}'; printf 'server listening on http://127.0.0.1:42437\\n'; exec sleep 60;;\n  debug) touch '{}'; exec sleep 60;;\n  *) exit 9;;\nesac\n",
        serve_pid_file.display(),
        debug_started.display(),
    );
    write_executable(&path, &script).unwrap();
    let (tx, stop) = tokio::sync::watch::channel(None);
    let waiter = tokio::spawn(async move {
        let bound = tokio::time::Instant::now() + Duration::from_secs(5);
        while !debug_started.exists() && tokio::time::Instant::now() < bound {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
        let _sent = tx.send(Some(143));
    });
    let err = preflight(
        &path,
        "opencode v2.6.3\n",
        dir.path(),
        dir.path(),
        &|_| {},
        &stop,
    )
    .await
    .unwrap_err();
    waiter.await.unwrap();
    assert_eq!(err, super::super::ReadyError::Signalled(143));
    tokio::task::spawn_blocking(craft_agent::settle_stops)
        .await
        .unwrap();
    #[cfg(target_os = "linux")]
    {
        let pid: u32 = std::fs::read_to_string(&serve_pid_file)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat"));
        let alive =
            stat.is_ok_and(|t| !t.split_once(") ").is_some_and(|(_, r)| r.starts_with('Z')));
        assert!(
            !alive,
            "server pid {pid} lingered after stop during debug agents"
        );
    }
}
