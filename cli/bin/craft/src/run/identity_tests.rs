use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use super::super::exe::write_executable;
use super::{Identity, of, opencode_default, said_within};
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
fn opencode_is_asked_its_default_once_where_its_tasks_run_and_its_known_version_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (repo, root) = (dir.path().join("repo"), dir.path().join("root"));
    std::fs::create_dir_all(&repo).unwrap();
    let oc = host(
        HostKind::OpenCode,
        stub(
            dir.path(),
            r#"[{"type":"document","info":{"model":"p/m"}}]"#,
        ),
    );
    let id = of(&oc, (&repo, &root), Some("opencode v2.5.1\n".into()));
    assert_eq!(
        id,
        Identity {
            version: Some("opencode v2.5.1".into()),
            default_model: Some("p/m".into()),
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
fn codex_and_pi_are_asked_nothing_and_a_delegated_opencode_nothing_either() {
    let dir = tempfile::tempdir().unwrap();
    let command = stub(dir.path(), "[]");
    for kind in [HostKind::Codex, HostKind::Pi] {
        let h = host(kind, command.clone());
        assert_eq!(of(&h, (dir.path(), dir.path()), None), Identity::default());
        assert_eq!(Identity::default().note(&h), None, "{kind:?}: no note");
    }
    let mut delegated = host(HostKind::OpenCode, command);
    delegated.delegate = Some(crate::run::delegate::Delegate::new(|_| true, |_| {}));
    let id = of(&delegated, (dir.path(), dir.path()), Some("v".into()));
    assert_eq!(id, Identity::default());
    assert_eq!(id.note(&delegated), None);
    assert!(calls(dir.path()).is_empty(), "{:?}", calls(dir.path()));
}

#[test]
fn an_opencode_that_cannot_say_its_default_leaves_it_unknown_with_one_note() {
    let dir = tempfile::tempdir().unwrap();
    let oc = host(HostKind::OpenCode, stub(dir.path(), "not json"));
    let id = of(
        &oc,
        (dir.path(), dir.path()),
        Some("opencode v2.5.1".into()),
    );
    assert_eq!(id.default_model, None);
    assert!(id.note(&oc).is_some_and(|n| n.contains("keeps every read")));
}

#[test]
fn a_1x_opencode_or_one_of_no_known_version_is_asked_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let oc = host(
        HostKind::OpenCode,
        stub(
            dir.path(),
            r#"[{"type":"document","info":{"model":"p/m"}}]"#,
        ),
    );
    for version in [Some("1.19.5"), None] {
        let id = of(&oc, (dir.path(), dir.path()), version.map(str::to_owned));
        assert_eq!(id.default_model, None, "{version:?}");
        assert!(id.note(&oc).is_some(), "{version:?}: noted");
    }
    assert!(calls(dir.path()).is_empty(), "{:?}", calls(dir.path()));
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
        Duration::from_millis(200),
    );
    assert_eq!(got, None);
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
}

#[test]
fn what_the_ask_started_is_killed_with_it_past_its_bound_or_left_holding_its_output() {
    let dir = tempfile::tempdir().unwrap();
    let pid = dir.path().join("pid");
    // A client that starts a server holding its output, then waits on it past the bound.
    let slow = dir.path().join("slow");
    let script = format!(
        "#!/bin/sh\nsleep 60 &\necho $! > '{}'\nwait\n",
        pid.display()
    );
    write_executable(&slow, &script).unwrap();
    let began = Instant::now();
    let got = said_within(
        &slow,
        &[],
        (dir.path(), dir.path()),
        Duration::from_millis(500),
    );
    assert_eq!(got, None);
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
    let server = std::fs::read_to_string(&pid).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !Path::new(&format!("/proc/{}", server.trim())).exists(),
        "the server it started is gone"
    );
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
        (dir.path(), dir.path()),
        Duration::from_secs(2),
    );
    assert_eq!(got, None, "an answer whose end never came is no answer");
    assert!(
        began.elapsed() < Duration::from_secs(10),
        "{:?}",
        began.elapsed()
    );
    let server = std::fs::read_to_string(&pid).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    assert!(!Path::new(&format!("/proc/{}", server.trim())).exists());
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
