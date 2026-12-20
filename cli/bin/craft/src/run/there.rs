//! The host as it runs in the repository a run reviews when that is not the checkout `review run`
//! was started in — craft's own worktree of the PR given, or the checkout a resumed run recorded
//! (realm `@nick/craft`, node #517). opencode is asked again which agents it has there: its
//! project-scoped agents (`.opencode/`, as `install.sh` lays them by default) live in the user's
//! checkout and are not in craft's worktree, and a task on a missing `review-task` would run on
//! opencode's writable default agent.

use std::path::Path;

use super::HostKind;
use super::host::Host;
use super::identity::Identity;
use super::opencode;
use super::reads::readable;

/// `host` as it runs in `repo`: opencode's agents listed there, less an own agent that may not
/// read craft's skills under `root` (node #953), with a fresh ephemeral server rooted in `repo` on
/// 2.x; another host as it is, and so is opencode whose tasks are delegated, which runs no
/// `opencode` of its own.
///
/// # Errors
/// Why opencode cannot run the review's tasks in `repo`, naming the worktree.
pub(crate) async fn host_in(
    host: &Host,
    repo: &Path,
    root: &Path,
    log: &dyn Fn(&str),
    stop: &tokio::sync::watch::Receiver<Option<u8>>,
) -> Result<Host, super::ReadyError> {
    if host.kind != HostKind::OpenCode || host.delegate.is_some() {
        return Ok(host.clone());
    }
    let explain = |why: String| {
        format!(
            "the review runs in {}, not in the checkout it was started from, and there {why}. Agents installed into a project (`.opencode/`, install.sh's default) are not in craft's own worktree of a pull request: install craft's OpenCode agents globally (`integrations/opencode/install.sh --global`) or, on OpenCode 2.x, add the craft package",
            repo.display()
        )
    };
    let mut stop_rx = stop.clone();
    let version = tokio::select! {
        biased;
        code = super::wait_stop(&mut stop_rx) => return Err(super::ReadyError::Signalled(code)),
        res = opencode::version_of(&host.command, repo) => {
            res.map_err(|w| super::ReadyError::Refused(explain(w)))?
        }
    };
    let ready = opencode::preflight(&host.command, &version, repo, root, log, stop)
        .await
        .map_err(|e| match e {
            super::ReadyError::Refused(w) => super::ReadyError::Refused(explain(w)),
            super::ReadyError::Signalled(c) => super::ReadyError::Signalled(c),
        })?;
    Ok(Host {
        agents: readable(ready.agents, &ready.reads, root, log),
        opencode_server: ready.server,
        identity: Identity::known(Some(ready.version)),
        ..host.clone()
    })
}

#[cfg(test)]
mod tests {
    use super::super::exe::write_executable;
    use super::super::models::{ModelTable, ThinkingTable};
    use super::*;

    /// A stand-in opencode 2.x whose `review-task` agent is there only in a directory holding a
    /// project `.opencode/`.
    fn project_scoped(dir: &Path) -> Host {
        let command = dir.join("opencode");
        let script = r#"#!/bin/sh
case "$1" in
  --version) echo 'opencode v2.2.7' ;;
  serve) printf 'server listening on http://127.0.0.1:42431\n'; exec sleep 60 ;;
  debug) if [ -d .opencode ]; then echo '[{"id":"build"},{"id":"review-task"}]'; else echo '[{"id":"build"}]'; fi ;;
  *) exit 9 ;;
esac
"#;
        write_executable(&command, script).unwrap();
        Host {
            kind: HostKind::OpenCode,
            models: ModelTable::default(),
            thinking: ThinkingTable::default(),
            command,
            agents: Some(vec!["build".into(), "review-task".into()]),
            delegate: None,
            opencode_server: None,
            identity: crate::run::identity::Identity::default(),
            derived_models: Vec::new(),
        }
    }

    #[tokio::test]
    async fn opencode_s_agents_are_listed_again_in_the_repository_the_run_reviews() {
        let dir = tempfile::tempdir().unwrap();
        let (checkout, worktree) = (dir.path().join("checkout"), dir.path().join("worktree"));
        std::fs::create_dir_all(checkout.join(".opencode")).unwrap();
        std::fs::create_dir_all(&worktree).unwrap();
        let host = project_scoped(dir.path());
        let (_tx, stop) = tokio::sync::watch::channel(None);
        let there = host_in(&host, &checkout, Path::new("/craft"), &|_| {}, &stop)
            .await
            .unwrap();
        assert_eq!(
            there.agents,
            Some(vec!["build".into(), "review-task".into()])
        );
        assert!(there.opencode_server.is_some());
        assert_eq!(
            there.identity,
            Identity::known(Some("opencode v2.2.7\n".into())),
            "what the preflight there said, for the run's attempt lines"
        );
        there.shutdown_server().await;
        let super::super::ReadyError::Refused(why) =
            host_in(&host, &worktree, Path::new("/craft"), &|_| {}, &stop)
                .await
                .unwrap_err()
        else {
            panic!("expected Refused");
        };
        for want in [
            worktree.display().to_string().as_str(),
            "review-task",
            "not in craft's own worktree",
            "install.sh --global",
        ] {
            assert!(why.contains(want), "{want} missing from: {why}");
        }
    }

    #[tokio::test]
    async fn a_delegated_opencode_runs_there_as_it_is_and_no_opencode_is_asked() {
        let dir = tempfile::tempdir().unwrap();
        let host = Host {
            command: "/no/opencode".into(),
            agents: Some(vec!["review-task".into()]),
            delegate: Some(super::super::delegate::Delegate::new(|_| true, |_| {})),
            opencode_server: None,
            identity: crate::run::identity::Identity::default(),
            ..project_scoped(dir.path())
        };
        let (_tx, stop) = tokio::sync::watch::channel(None);
        let there = host_in(
            &host,
            &dir.path().join("worktree"),
            Path::new("/craft"),
            &|_| {},
            &stop,
        )
        .await
        .unwrap();
        assert_eq!(there.agents, host.agents);
        assert!(there.delegate.is_some());
    }

    #[tokio::test]
    async fn another_host_runs_there_as_it_is() {
        let host = Host {
            kind: HostKind::Pi,
            models: ModelTable::default(),
            thinking: ThinkingTable::default(),
            command: "/no/pi".into(),
            agents: None,
            delegate: None,
            opencode_server: None,
            identity: crate::run::identity::Identity::default(),
            derived_models: Vec::new(),
        };
        let (_tx, stop) = tokio::sync::watch::channel(None);
        let there = host_in(
            &host,
            Path::new("/nowhere"),
            Path::new("/craft"),
            &|_| {},
            &stop,
        )
        .await
        .unwrap();
        assert_eq!(there.command, host.command);
    }
}
