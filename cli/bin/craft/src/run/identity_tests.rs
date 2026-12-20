use std::path::{Path, PathBuf};

use super::super::exe::write_executable;
use super::{AgentModels, Identity, Via, of, opencode_default};
use crate::run::HostKind;
use crate::run::host::Host;
use crate::run::models::thinking_table;

fn host(kind: HostKind, command: PathBuf) -> Host {
    Host {
        kind,
        models: std::iter::empty().collect(),
        thinking: thinking_table("", "--thinking").unwrap(),
        command,
        agents: None,
        delegate: None,
        opencode_server: None,
        identity: Identity::default(),
        derived_models: Vec::new(),
    }
}

/// An OpenCode at `command` whose preflight said `version`.
fn opencode(command: PathBuf, version: Option<&str>) -> Host {
    let mut h = host(HostKind::OpenCode, command);
    h.identity = Identity::known(version.map(str::to_owned));
    h
}

/// `review-task`, naming no model of its own, and `rust-reviewer`, on `q/b`.
fn agents() -> AgentModels {
    [
        ("review-task".to_owned(), None),
        ("rust-reviewer".to_owned(), Some("q/b".to_owned())),
    ]
    .into_iter()
    .collect()
}

const AGENTS: &str = r#"[{"id":"review-task"},{"id":"rust-reviewer","model":"q/b"}]"#;
const CONFIG: &str = r#"[{"type":"document","info":{"model":"p/m"}}]"#;

/// A stub host in `dir` that logs each call's words, directory, plugin root and the task marker
/// craft sets to `calls`, and answers `debug config` with `config` and `debug agents` with `AGENTS`.
fn stub(dir: &Path, config: &str) -> PathBuf {
    let path = dir.join("host");
    let script = format!(
        "#!/bin/sh\necho \"$* | $(pwd) | $CLAUDE_PLUGIN_ROOT | $CRAFT_RETRO_HOOK\" >> '{}'\ncase \"$1 $2\" in 'debug config') cat <<'EOF'\n{config}\nEOF\n;; 'debug agents') echo '{AGENTS}';; *) exit 1;; esac\n",
        dir.join("calls").display()
    );
    write_executable(&path, &script).unwrap();
    path
}

fn calls(dir: &Path) -> Vec<String> {
    std::fs::read_to_string(dir.join("calls"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect()
}

async fn asked(h: &Host, dir: &Path) -> Identity {
    of(h, (dir, dir)).await
}

#[tokio::test]
async fn opencode_2x_is_asked_as_its_tasks_run_with_no_flag_of_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, root) = (dir.path().join("repo"), dir.path().join("root"));
    std::fs::create_dir_all(&repo).unwrap();
    let oc = opencode(stub(dir.path(), CONFIG), Some("opencode v2.5.1\n"));
    let id = of(&oc, (&repo, &root)).await;
    assert_eq!(
        id,
        Identity {
            version: Some("opencode v2.5.1".into()),
            default_model: Some("p/m".into()),
            agent_models: Some(agents()),
            asked: Some(Via::tasks(&oc, &root, &repo)),
        }
    );
    let repo = repo.canonicalize().unwrap();
    let as_a_task = |words: &str| format!("{words} | {} | {} | 0", repo.display(), root.display());
    assert_eq!(
        calls(dir.path()),
        [as_a_task("debug config"), as_a_task("debug agents")],
        "the task's directory, plugin root and marker, and no `--standalone`"
    );
    assert_eq!(id.note(&oc), None);
}

#[tokio::test]
async fn the_ask_reaches_the_host_exactly_as_a_task_s_run_does() {
    use craft_agent::AgentBackend;
    let dir = tempfile::tempdir().unwrap();
    let (repo, root) = (dir.path().join("repo"), dir.path().join("root"));
    std::fs::create_dir_all(&repo).unwrap();
    let oc = opencode(stub(dir.path(), CONFIG), Some("opencode v2.5.1"));
    let _asked = of(&oc, (&repo, &root)).await;
    let request = craft_agent::AgentRequest {
        label: "t".into(),
        agent: None,
        prompt: "p".into(),
        model: None,
        thinking: None,
        schema: None,
        allowed_tools: Vec::new(),
        cwd: repo.clone(),
        needs_skills: true,
        extra_read_files: Vec::new(),
        extra_read_dirs: Vec::new(),
    };
    let _ran = Via::tasks(&oc, &root, &repo).opencode().run(&request).await;
    let lines = calls(dir.path());
    let how = |l: &String| l.split_once(" | ").map(|(_, how)| how.to_owned());
    let task = lines.iter().find(|l| l.starts_with("run ")).and_then(how);
    assert!(task.is_some(), "{lines:?}");
    for ask in lines.iter().filter(|l| l.starts_with("debug ")) {
        assert_eq!(how(ask), task, "{lines:?}");
        assert!(!ask.contains("--standalone"), "{ask}");
    }
}

#[test]
fn a_task_runs_on_its_agent_s_own_model_else_the_configuration_s_else_unknown() {
    let dir = Path::new("/r");
    let oc = opencode("/oc".into(), Some("v"));
    let via = Via::tasks(&oc, Path::new("/root"), dir);
    let id = Identity {
        version: Some("v".into()),
        default_model: Some("p/a".into()),
        agent_models: Some(agents()),
        asked: Some(via.clone()),
    };
    let on = |id: &Identity, agent: Option<&str>| id.default_for(agent, Some(&via));
    assert_eq!(on(&id, Some("rust-reviewer")).as_deref(), Some("q/b"));
    assert_eq!(on(&id, Some("review-task")).as_deref(), Some("p/a"));
    assert_eq!(
        on(&id, Some("unlisted")),
        None,
        "an agent the list does not name"
    );
    assert_eq!(on(&id, None).as_deref(), Some("p/a"));
    let unlisted = Identity {
        agent_models: None,
        ..id.clone()
    };
    assert_eq!(on(&unlisted, Some("rust-reviewer")), None, "no list read");
    let unconfigured = Identity {
        default_model: None,
        ..id
    };
    assert_eq!(on(&unconfigured, Some("review-task")), None);
    assert_eq!(
        on(&unconfigured, Some("rust-reviewer")).as_deref(),
        Some("q/b")
    );
}

#[test]
fn a_task_run_otherwise_than_the_host_was_asked_runs_on_an_unknown_model() {
    let oc = opencode("/oc".into(), Some("v"));
    let via = Via::tasks(&oc, Path::new("/root"), Path::new("/r"));
    let id = Identity {
        version: Some("v".into()),
        default_model: Some("p/a".into()),
        agent_models: Some(agents()),
        asked: Some(via.clone()),
    };
    let elsewhere = Via {
        cwd: "/worktree".into(),
        ..via.clone()
    };
    let other_env = Via {
        env: vec![("CLAUDE_PLUGIN_ROOT".into(), "/other".into())],
        ..via.clone()
    };
    let other_cli = Via {
        command: "/other-opencode".into(),
        ..via.clone()
    };
    let other_server = Via {
        server: Some("http://127.0.0.1:41111".into()),
        ..via.clone()
    };
    for (what, task) in [
        ("another directory", Some(&elsewhere)),
        ("another environment", Some(&other_env)),
        ("another CLI", Some(&other_cli)),
        ("another server", Some(&other_server)),
        ("run no way the binary knows", None),
    ] {
        assert_eq!(id.default_for(Some("review-task"), task), None, "{what}");
    }
    let never = Identity { asked: None, ..id };
    assert_eq!(
        never.default_for(None, Some(&via)),
        None,
        "a host asked nothing"
    );
}

#[tokio::test]
async fn codex_and_pi_are_asked_nothing_and_a_delegated_opencode_nothing_either() {
    let dir = tempfile::tempdir().unwrap();
    let command = stub(dir.path(), "[]");
    for kind in [HostKind::Codex, HostKind::Pi] {
        let h = host(kind, command.clone());
        assert_eq!(asked(&h, dir.path()).await, Identity::default());
        assert_eq!(Identity::default().note(&h), None, "{kind:?}: no note");
    }
    let mut delegated = opencode(command, Some("opencode v2.5.1"));
    delegated.delegate = Some(crate::run::delegate::Delegate::new(|_| true, |_| {}));
    let id = asked(&delegated, dir.path()).await;
    assert_eq!(id, Identity::default());
    assert_eq!(id.note(&delegated), None);
    assert!(calls(dir.path()).is_empty(), "{:?}", calls(dir.path()));
}

#[tokio::test]
async fn an_opencode_that_cannot_say_its_configuration_s_model_leaves_it_unknown_with_one_note() {
    let dir = tempfile::tempdir().unwrap();
    let oc = opencode(stub(dir.path(), "not json"), Some("opencode v2.5.1"));
    let id = asked(&oc, dir.path()).await;
    assert_eq!(id.default_model, None);
    let note = id.note(&oc).unwrap();
    assert!(
        note.contains("model of its configuration")
            && note.contains("whose request and agent name no model"),
        "{note}"
    );
    let unlisted = Identity {
        agent_models: None,
        ..id
    };
    let note = unlisted.note(&oc).unwrap();
    assert!(note.contains("could not be listed"), "{note}");
}

#[tokio::test]
async fn a_1x_opencode_or_one_of_no_known_version_is_asked_nothing_and_said_so() {
    let dir = tempfile::tempdir().unwrap();
    for (version, said) in [
        (
            Some("1.19.5"),
            "OpenCode 1.x is not asked the model it runs a task on: the shadow of narrowing keeps every read of a task whose request names no model",
        ),
        (
            None,
            "OpenCode did not say its version: the shadow of narrowing keeps every read of this run",
        ),
    ] {
        let oc = opencode(stub(dir.path(), CONFIG), version);
        let id = asked(&oc, dir.path()).await;
        assert_eq!(id.default_model, None, "{version:?}");
        assert_eq!(id.note(&oc).as_deref(), Some(said), "{version:?}");
    }
    assert!(calls(dir.path()).is_empty(), "{:?}", calls(dir.path()));
}

#[tokio::test]
async fn an_opencode_whose_every_tier_names_a_model_is_asked_nothing_and_says_nothing_wanting() {
    let dir = tempfile::tempdir().unwrap();
    let mut oc = opencode(stub(dir.path(), CONFIG), Some("opencode v2.5.1"));
    oc.models = ["opus", "sonnet", "haiku"]
        .into_iter()
        .map(|t| (t.to_owned(), "p/x".to_owned()))
        .collect();
    let id = asked(&oc, dir.path()).await;
    assert_eq!(id.default_model, None);
    assert_eq!(id.note(&oc), None);
    assert!(calls(dir.path()).is_empty(), "{:?}", calls(dir.path()));
    oc.models.remove("haiku");
    assert_eq!(
        asked(&oc, dir.path()).await.default_model.as_deref(),
        Some("p/m")
    );
}

#[test]
fn the_last_layer_naming_a_model_is_the_default_in_either_spelling() {
    let two = r#"[{"type":"document","info":{"model":{"providerID":"p","model":"m1"}}},
        {"type":"document","info":{"model":"q/m2"}},{"type":"directory"},{"type":"document","info":{}}]"#;
    assert_eq!(opencode_default(two).as_deref(), Some("q/m2"));
    let one = r#"[{"type":"document","info":{"model":{"providerID":"p","model":"m1"}}}]"#;
    assert_eq!(opencode_default(one).as_deref(), Some("p/m1"));
    for none in [r#"[{"info":{}}]"#, "not json", r#"{"model":"x"}"#] {
        assert_eq!(opencode_default(none), None, "{none}");
    }
}

#[test]
fn via_debug_redacts_opencode_server_passwords() {
    use craft_agent::opencode::server::{PASSWORD_ENV, SERVER_PASSWORD_ENV};
    let via = Via {
        command: PathBuf::from("/oc"),
        env: vec![
            ("CLAUDE_PLUGIN_ROOT".into(), "/root".into()),
            (PASSWORD_ENV.into(), "secret-pw".into()),
            (SERVER_PASSWORD_ENV.into(), "secret-pw".into()),
        ],
        cwd: PathBuf::from("/repo"),
        server: Some("http://127.0.0.1:42421".into()),
    };
    let dbg = format!("{via:?}");
    assert!(!dbg.contains("secret-pw"), "{dbg}");
    assert!(dbg.contains("<redacted>"), "{dbg}");
    assert!(dbg.contains("/root"), "{dbg}");
    assert!(dbg.contains("http://127.0.0.1:42421"), "{dbg}");
}
