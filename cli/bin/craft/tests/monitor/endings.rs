use super::{audit_fixture, executions, triage_fixture};

#[test]
fn completed_audit_retains_verdict_report_and_every_finished_attempt() {
    let b = audit_fixture::Bench::new();
    b.expect(&b.start("codex", "ok"), 0);
    let found = executions(&b.path("home/.craft/runs"));
    assert_eq!(found.len(), 1);
    let s = &found[0].snapshot;
    assert_eq!(found[0].status, "finished");
    assert_eq!(s.kind, "audit");
    assert_eq!(s.verdict.as_deref(), Some("Approve"));
    assert!(s.report.as_deref().unwrap().ends_with("report.md"));
    assert!(!s.attempts.is_empty());
    assert!(
        s.attempts
            .iter()
            .all(|a| a.status == "finished" && a.finished_ms.is_some())
    );
    assert_eq!(
        s.run.as_deref(),
        Some(b.path("run").canonicalize().unwrap().to_str().unwrap())
    );
}

#[test]
fn a_usage_stop_resumes_as_a_new_successful_execution_of_the_same_run() {
    let b = triage_fixture::Bench::new();
    b.expect(&b.start("codex", "limit"), 1);
    let store = b.path("home/.craft/runs");
    let before = executions(&store).remove(0);
    assert_eq!(before.status, "interrupted");
    assert!(
        before
            .snapshot
            .attempts
            .iter()
            .any(|a| a.status == "failed")
    );
    b.expect(&b.resume("codex", "ok"), 0);
    let found = executions(&store);
    let after = found
        .iter()
        .find(|r| r.snapshot.id != before.snapshot.id)
        .unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(after.status, "finished");
    assert_eq!(after.snapshot.run, before.snapshot.run);
    assert!(!after.snapshot.attempts.is_empty());
}

#[test]
fn preflight_refusals_keep_terminal_snapshots_without_inventing_attempts() {
    let b = triage_fixture::Bench::new();
    let out = b
        .delegated("opencode", "ok")
        .args(["--thinking", "high"])
        .output()
        .unwrap();
    b.expect(&out, 2);
    let found = executions(&b.path("home/.craft/runs"));
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].status, "interrupted");
    assert!(found[0].snapshot.attempts.is_empty());
    assert!(found[0].snapshot.finished_ms.is_some());
    let repo = b.path("repo").canonicalize().unwrap().display().to_string();
    assert_eq!(
        found[0].snapshot.repo, repo,
        "--repo names it, not the caller"
    );
}

#[test]
fn a_refused_triage_without_repo_is_filed_under_its_cwd() {
    let b = triage_fixture::Bench::new();
    let out = b
        .command("codex", "ok")
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--report")
        .arg(b.path("report.md"))
        .args(["--thinking", "high"])
        .output()
        .unwrap();
    b.expect(&out, 2);
    let found = executions(&b.path("home/.craft/runs"));
    assert_eq!(found.len(), 1);
    let repo = b.path("repo").canonicalize().unwrap().display().to_string();
    assert_eq!(found[0].snapshot.repo, repo);
}

#[test]
fn resuming_an_audit_keeps_its_repository_not_the_callers_directory() {
    let b = audit_fixture::Bench::new();
    b.expect(&b.start("codex", "ok"), 0);
    b.expect(&b.resume("codex", "ok"), 0);
    let found = executions(&b.path("home/.craft/runs"));
    assert_eq!(found.len(), 2);
    let repo = b.path("repo").canonicalize().unwrap().display().to_string();
    assert!(found.iter().all(|r| r.snapshot.repo == repo), "{found:#?}");
}

#[test]
fn resuming_a_terminal_triage_keeps_its_repository_not_the_callers_directory() {
    let b = triage_fixture::Bench::new();
    b.expect(&b.start("codex", "ok"), 0);
    b.expect(&b.resume("codex", "ok"), 0);
    let found = executions(&b.path("home/.craft/runs"));
    assert_eq!(found.len(), 2);
    let repo = b.path("repo").canonicalize().unwrap().display().to_string();
    assert!(found.iter().all(|r| r.snapshot.repo == repo), "{found:#?}");
}
