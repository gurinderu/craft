use super::*;
use crate::run::events::Sink;
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[test]
fn agy_is_named_in_the_live_snapshot() {
    // Recorder publishes under HOME on construction. Give only the child a private store.
    const CHILD: &str = "CRAFT_TEST_MONITOR_HOME";
    if let Some(home) = std::env::var_os(CHILD) {
        let home = Path::new(&home);
        assert_eq!(craft_store::read::home().as_deref(), Some(home));
        let _sink = Sink::new(false).monitoring("review", HostKind::Agy, home, None);
        let store = craft_store::read::home_store().unwrap();
        let (found, warnings) = craft_store::monitor::read(&store).unwrap();
        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(found.len(), 1);
        let snapshot = &found[0].snapshot;
        assert_eq!(snapshot.status, "running");
        assert_eq!(snapshot.backend, "agy");
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "run::monitor::tests::agy_is_named_in_the_live_snapshot",
        ])
        .env(CHILD, home.path())
        .env("HOME", home.path())
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success() && said.contains("1 passed"),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn recorder(store: &Path) -> Recorder {
    Recorder {
        store: store.to_owned(),
        snapshot: Snapshot::new("/repo".into(), "review".into(), "pi".into()).unwrap(),
        round: 0,
        warned: None,
        json: true,
    }
}

fn started(id: &str) -> Event {
    Event::TaskStarted {
        id: id.into(),
        label: "lens".into(),
        agent: Some("requested-agent".into()),
        model: Some("requested-model".into()),
        tier: "opus".into(),
    }
}

#[test]
fn repeated_rounds_retain_attempts_and_requested_identity_never_becomes_actual() {
    let dir = tempfile::tempdir().unwrap();
    let mut r = recorder(dir.path());
    r.observe(&Event::Round {
        round: 2,
        phase: "lenses".into(),
        tasks: 1,
    });
    r.observe(&started("a"));
    r.observe(&Event::TaskFailed {
        id: "a".into(),
        reason: "no answer".into(),
    });
    r.observe(&Event::Round {
        round: 3,
        phase: "lenses".into(),
        tasks: 1,
    });
    r.observe(&started("a"));
    r.observe(&Event::TaskFinished {
        id: "a".into(),
        tokens: Some(25),
        cost_usd: Some(0.2),
    });
    r.observe(&Event::Phase {
        name: "verify".into(),
    });
    r.observe(&started("b"));
    r.observe(&Event::result(None, Some("/gone/run".into()), (false, 1)));
    let (found, warnings) = craft_store::monitor::read(dir.path()).unwrap();
    assert!(warnings.is_empty());
    let s = &found[0].snapshot;
    assert_eq!(found[0].status, "interrupted");
    assert_eq!(s.attempts.len(), 3);
    let a = &s.attempts;
    assert_eq!(
        (a[0].round, a[0].attempt, a[1].round, a[1].attempt),
        (2, 1, 3, 2)
    );
    assert_eq!(
        (&*a[0].status, &*a[1].status, &*a[2].status),
        ("failed", "finished", "interrupted")
    );
    assert_eq!(a[0].reason.as_deref(), Some("no answer"));
    assert_eq!(a[1].tokens, Some(25));
    assert_eq!(a[1].cost_usd, Some(0.2));
    assert!(
        a.iter()
            .all(|a| a.finished_ms.is_some_and(|end| end >= a.started_ms))
    );
    assert!(a.iter().all(|a| a.actual_models.is_empty()
        && a.actual_agent.is_none()
        && a.identity_source.is_none()));
    assert_eq!(a[0].agent.as_deref(), Some("requested-agent"));
    assert_eq!(a[0].model.as_deref(), Some("requested-model"));
    assert_eq!(a[2].phase, "verify");
}

#[test]
fn late_and_unknown_task_events_do_not_overwrite_finished_attempts() {
    let dir = tempfile::tempdir().unwrap();
    let mut r = recorder(dir.path());
    r.observe(&started("first"));
    r.observe(&Event::TaskFinished {
        id: "first".into(),
        tokens: Some(5),
        cost_usd: None,
    });
    let first = r.snapshot.attempts[0].clone();
    r.observe(&started("second"));
    r.observe(&Event::TaskFailed {
        id: "first".into(),
        reason: "late".into(),
    });
    r.observe(&Event::TaskFailed {
        id: "unknown".into(),
        reason: "wrong".into(),
    });
    assert_eq!(r.snapshot.attempts[0], first);
    assert_eq!(r.snapshot.attempts[1].status, "running");
}

#[cfg(unix)]
#[test]
fn canonical_identity_resolves_missing_children_through_existing_symlink_parents() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("real")).unwrap();
    std::os::unix::fs::symlink(dir.path().join("real"), dir.path().join("link")).unwrap();
    assert_eq!(
        path_name(&dir.path().join("link/missing/run")),
        dir.path()
            .canonicalize()
            .unwrap()
            .join("real/missing/run")
            .display()
            .to_string()
    );
}

#[test]
fn publication_precedes_a_broken_queue_and_also_runs_without_events() {
    for json in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let mut sink = Sink::with(json, 1, Duration::ZERO, |_| false);
        sink.attach_monitor(Arc::new(Mutex::new(recorder(dir.path()))));
        for _ in 0..30 {
            sink.emit(Event::Phase {
                name: "quiet".into(),
            });
        }
        sink.emit(started("a"));
        sink.emit(Event::Task {
            key: 1,
            id: "a".into(),
            label: "lens".into(),
            agent: None,
            model: None,
            cwd: "/repo".into(),
            prompt: "SECRET PROMPT".into(),
        });
        sink.emit(Event::result(None, None, (true, 0)));
        let (found, warnings) = craft_store::monitor::read(dir.path()).unwrap();
        assert!(warnings.is_empty());
        assert_eq!(found[0].status, "finished");
        assert_eq!(found[0].snapshot.attempts.len(), 1);
        assert!(
            !serde_json::to_string(&found[0].snapshot)
                .unwrap()
                .contains("SECRET PROMPT")
        );
    }
}

#[test]
fn drop_interrupts_active_attempts_and_write_failure_does_not_lose_memory() {
    let dir = tempfile::tempdir().unwrap();
    let blocked = dir.path().join("executions");
    std::fs::write(&blocked, "blocked").unwrap();
    let mut r = recorder(dir.path());
    r.observe(&started("a"));
    assert!(
        r.warned
            .as_deref()
            .is_some_and(|w| w.contains("executions"))
    );
    assert_eq!(r.snapshot.attempts.len(), 1);
    std::fs::remove_file(blocked).unwrap();
    drop(r);
    let (found, warnings) = craft_store::monitor::read(dir.path()).unwrap();
    assert!(warnings.is_empty());
    assert_eq!(found[0].status, "interrupted");
    assert_eq!(found[0].snapshot.attempts[0].status, "interrupted");
}

#[test]
fn terminal_kinds_keep_their_report_and_outcome_and_run_identity() {
    for code in [0, 1, 130] {
        let events = [
            Event::Result {
                verdict: "Block".into(),
                report: Some("/report".into()),
                run: None,
                findings: 0,
                finished: code == 0,
                says_next: false,
                exit_code: code,
            },
            Event::AuditResult {
                verdict: Some("Warning".into()),
                report: Some("/report".into()),
                unread: None,
                unjudged: None,
                run: None,
                stopped: None,
                finished: code == 0,
                says_next: false,
                exit_code: code,
            },
            Event::TriageResult {
                plan_file: Some("/report".into()),
                summary: None,
                run: None,
                stopped: None,
                finished: code == 0,
                says_next: false,
                exit_code: code,
            },
        ];
        for event in events {
            let dir = tempfile::tempdir().unwrap();
            let mut r = recorder(dir.path());
            r.observe(&Event::RunIdentified {
                run: "/retained/run".into(),
                repo: Some("/actual/repo".into()),
            });
            r.observe(&event);
            assert_eq!(
                r.snapshot.status,
                if code == 0 { "finished" } else { "interrupted" }
            );
            assert_eq!(r.snapshot.report.as_deref(), Some("/report"));
            assert_eq!(r.snapshot.run.as_deref(), Some("/retained/run"));
            assert_eq!(r.snapshot.repo, "/actual/repo");
        }
    }
}
