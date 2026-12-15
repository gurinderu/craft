use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::super::exe::write_executable;
use craft_review::cancel::Cancel;

use super::{AgentModels, Identity, of, opencode_default, said_within};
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
        identity: Identity::default(),
    }
}

/// An OpenCode at `command` whose preflight said `version` and listed `review-task`, naming no
/// model of its own, and `rust-reviewer`, on `q/b`.
fn opencode(command: PathBuf, version: Option<&str>) -> Host {
    let mut h = host(HostKind::OpenCode, command);
    h.identity = Identity::known(version.map(str::to_owned), Some(agents()));
    h
}

fn agents() -> AgentModels {
    [
        ("review-task".to_owned(), None),
        ("rust-reviewer".to_owned(), Some("q/b".to_owned())),
    ]
    .into_iter()
    .collect()
}

fn asked(h: &Host, dir: &Path) -> Identity {
    of(h, (dir, dir), &Cancel::default())
}

/// A stub host in `dir` that logs each call's words, directory and plugin root to `calls`, and
/// answers `debug config` with `config`.
fn stub(dir: &Path, config: &str) -> PathBuf {
    let path = dir.join("host");
    let script = format!(
        "#!/bin/sh\necho \"$* | $(pwd) | $CLAUDE_PLUGIN_ROOT\" >> '{}'\ncase \"$1 $2 $3\" in '--standalone debug config') cat <<'EOF'\n{config}\nEOF\n;; *) exit 1;; esac\n",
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

#[test]
fn opencode_2x_is_asked_its_configuration_once_where_its_tasks_run_its_preflight_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, root) = (dir.path().join("repo"), dir.path().join("root"));
    std::fs::create_dir_all(&repo).unwrap();
    let config = r#"[{"type":"document","info":{"model":"p/m"}}]"#;
    let oc = opencode(stub(dir.path(), config), Some("opencode v2.5.1\n"));
    let id = of(&oc, (&repo, &root), &Cancel::default());
    assert_eq!(
        id,
        Identity {
            version: Some("opencode v2.5.1".into()),
            default_model: Some("p/m".into()),
            agent_models: Some(agents()),
        }
    );
    let repo = repo.canonicalize().unwrap();
    assert_eq!(
        calls(dir.path()),
        [format!(
            "--standalone debug config | {} | {}",
            repo.display(),
            root.display()
        )]
    );
    assert_eq!(id.note(&oc), None);
}

#[test]
fn a_task_runs_on_its_agent_s_own_model_else_the_configuration_s_else_unknown() {
    let id = Identity {
        version: Some("v".into()),
        default_model: Some("p/a".into()),
        agent_models: Some(agents()),
    };
    assert_eq!(
        id.default_for(Some("rust-reviewer")).as_deref(),
        Some("q/b")
    );
    assert_eq!(id.default_for(Some("review-task")).as_deref(), Some("p/a"));
    assert_eq!(
        id.default_for(Some("unlisted")),
        None,
        "an agent the list does not name"
    );
    assert_eq!(id.default_for(None).as_deref(), Some("p/a"));
    let unlisted = Identity {
        agent_models: None,
        ..id.clone()
    };
    assert_eq!(
        unlisted.default_for(Some("rust-reviewer")),
        None,
        "no list read"
    );
    let unconfigured = Identity {
        default_model: None,
        ..id
    };
    assert_eq!(unconfigured.default_for(Some("review-task")), None);
    assert_eq!(
        unconfigured.default_for(Some("rust-reviewer")).as_deref(),
        Some("q/b")
    );
}

#[test]
fn codex_and_pi_are_asked_nothing_and_a_delegated_opencode_nothing_either() {
    let dir = tempfile::tempdir().unwrap();
    let command = stub(dir.path(), "[]");
    for kind in [HostKind::Codex, HostKind::Pi] {
        let h = host(kind, command.clone());
        assert_eq!(asked(&h, dir.path()), Identity::default());
        assert_eq!(Identity::default().note(&h), None, "{kind:?}: no note");
    }
    let mut delegated = opencode(command, Some("opencode v2.5.1"));
    delegated.delegate = Some(crate::run::delegate::Delegate::new(|_| true, |_| {}));
    let id = asked(&delegated, dir.path());
    assert_eq!(id, Identity::default());
    assert_eq!(id.note(&delegated), None);
    assert!(calls(dir.path()).is_empty(), "{:?}", calls(dir.path()));
}

#[test]
fn an_opencode_that_cannot_say_its_configuration_s_model_leaves_it_unknown_with_one_note() {
    let dir = tempfile::tempdir().unwrap();
    let oc = opencode(stub(dir.path(), "not json"), Some("opencode v2.5.1"));
    let id = asked(&oc, dir.path());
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

#[test]
fn a_1x_opencode_or_one_of_no_known_version_is_asked_nothing_and_said_so() {
    let dir = tempfile::tempdir().unwrap();
    let config = r#"[{"type":"document","info":{"model":"p/m"}}]"#;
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
        let oc = opencode(stub(dir.path(), config), version);
        let id = asked(&oc, dir.path());
        assert_eq!(id.default_model, None, "{version:?}");
        assert_eq!(id.note(&oc).as_deref(), Some(said), "{version:?}");
    }
    assert!(calls(dir.path()).is_empty(), "{:?}", calls(dir.path()));
}

#[test]
fn an_opencode_whose_every_tier_names_a_model_is_asked_nothing_and_says_nothing_wanting() {
    let dir = tempfile::tempdir().unwrap();
    let config = r#"[{"type":"document","info":{"model":"p/m"}}]"#;
    let mut oc = opencode(stub(dir.path(), config), Some("opencode v2.5.1"));
    oc.models = ["opus", "sonnet", "haiku"]
        .into_iter()
        .map(|t| (t.to_owned(), "p/x".to_owned()))
        .collect();
    let id = asked(&oc, dir.path());
    assert_eq!(id.default_model, None);
    assert_eq!(id.note(&oc), None);
    assert!(calls(dir.path()).is_empty(), "{:?}", calls(dir.path()));
    oc.models.remove("haiku");
    assert_eq!(asked(&oc, dir.path()).default_model.as_deref(), Some("p/m"));
}

#[test]
fn a_host_that_does_not_answer_within_its_bound_is_killed_and_said_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let slow = dir.path().join("slow");
    write_executable(&slow, "#!/bin/sh\nsleep 30\necho late\n").unwrap();
    let began = Instant::now();
    let got = said_within(
        &slow,
        &[],
        (dir.path(), dir.path()),
        (Duration::from_millis(200), &Cancel::default()),
    );
    assert_eq!(got, None);
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
}

/// A client in `dir` that starts a server, writing its pid to `pid`, and `then`.
fn client(dir: &Path, name: &str, pid: &Path, then: &str) -> PathBuf {
    let path = dir.join(name);
    let script = format!(
        "#!/bin/sh\n{then}sleep 60 &\necho $! > '{}'\nwait\n",
        pid.display()
    );
    write_executable(&path, &script).unwrap();
    path
}

/// Whether the process whose pid `pid` holds is gone.
fn gone(pid: &Path) -> bool {
    let server = std::fs::read_to_string(pid).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    !Path::new(&format!("/proc/{}", server.trim())).exists()
}

#[test]
fn what_the_ask_started_is_killed_with_it_past_its_bound_on_the_stop_or_left_holding_its_output() {
    let dir = tempfile::tempdir().unwrap();
    let pid = dir.path().join("pid");
    let at = (dir.path(), dir.path());
    // A client that starts a server holding its output, then waits on it past the bound.
    let slow = client(dir.path(), "slow", &pid, "");
    let began = Instant::now();
    let got = said_within(
        &slow,
        &[],
        at,
        (Duration::from_millis(500), &Cancel::default()),
    );
    assert_eq!(got, None);
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
    assert!(gone(&pid), "the server it started is gone");
    // The same, stopped with the run well before its bound.
    let stop = Cancel::default();
    let stopping = {
        let stop = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            stop.cancel();
        })
    };
    let began = Instant::now();
    let got = said_within(&slow, &[], at, (Duration::from_secs(60), &stop));
    stopping.join().unwrap();
    assert_eq!(got, None);
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
    assert!(gone(&pid), "the server it started is gone with the stop");
    // A client that answers and exits, its server still holding the output.
    let quick = dir.path().join("quick");
    let script = format!(
        "#!/bin/sh\necho said\nsleep 60 &\necho $! > '{}'\n",
        pid.display()
    );
    write_executable(&quick, &script).unwrap();
    let began = Instant::now();
    let got = said_within(
        &quick,
        &[],
        at,
        (Duration::from_secs(2), &Cancel::default()),
    );
    assert_eq!(got, None, "an answer whose end never came is no answer");
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
    assert!(gone(&pid));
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
