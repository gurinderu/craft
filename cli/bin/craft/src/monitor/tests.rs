use craft_store::monitor::{Attempt, Snapshot};

use super::reader::{Reader, Run};
use super::{Selection, nodes};

fn attempt(finished: Option<u64>, status: &str) -> Attempt {
    Attempt {
        id: "lint".into(),
        label: "lint".into(),
        phase: "lenses".into(),
        round: 1,
        attempt: 2,
        agent: Some("review-task".into()),
        model: None,
        tier: "strong".into(),
        actual_agent: None,
        actual_models: Vec::new(),
        identity_source: None,
        started_ms: 1_000,
        finished_ms: finished,
        status: status.into(),
        reason: None,
        tokens: None,
        cost_usd: None,
    }
}

fn execution(status: &str, attempts: Vec<Attempt>) -> Snapshot {
    let mut s = Snapshot::new("/p".into(), "audit".into(), "codex".into()).unwrap();
    s.id = "e1".into();
    s.run = Some("/runs/r1".into());
    s.status = status.into();
    s.started_ms = 1_000;
    s.updated_ms = 61_000;
    s.attempts = attempts;
    s
}

fn run(repo: &str, live: bool, executions: Vec<Snapshot>) -> Run {
    Run {
        key: "run:/runs/r1".into(),
        repo: repo.into(),
        kind: "audit".into(),
        backend: "codex".into(),
        status: "finished".into(),
        verdict: None,
        started_ms: 1_000,
        live,
        executions,
        record: None,
    }
}

#[test]
fn every_level_of_the_tree_has_a_stable_key_label_and_detail() {
    let s = execution("finished", vec![attempt(Some(5_000), "finished")]);
    let projects = nodes::projects(&[run("/p", true, vec![s]), run("", false, Vec::new())]);
    let keys: Vec<_> = projects.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(keys, ["project:", "project:/p"]);
    assert_eq!(projects[0].label, "(project not recorded)");
    assert!(!projects[0].live);
    let project = &projects[1];
    assert_eq!(
        (project.label.as_str(), project.detail.as_str()),
        ("/p", "/p")
    );
    assert!(project.live, "a live run makes its project live");
    let e = &project.children[0].children[0];
    assert_eq!(e.key, "execution:e1");
    assert!(
        e.label.starts_with("e1 · codex · [finished]"),
        "{}",
        e.label
    );
    assert!(e.detail.contains("Run: /runs/r1"), "{}", e.detail);
    let phase = &e.children[0];
    assert_eq!(
        (phase.key.as_str(), phase.label.as_str()),
        ("execution:e1:phase:001 lenses", "001 lenses")
    );
    let a = &phase.children[0];
    assert_eq!(a.key, "execution:e1:task:1:lint:2");
    assert_eq!(a.status, "finished");
    assert!(
        a.label
            .starts_with("lint #2 [finished] · agent=unknown · model=unknown"),
        "{}",
        a.label
    );
    assert!(
        a.label.ends_with("0m 04s"),
        "a finished attempt is not last observed: {}",
        a.label
    );
    assert!(
        a.detail.contains("Identity source: not reported by host"),
        "{}",
        a.detail
    );
}

#[test]
fn an_unfinished_attempt_takes_its_dead_executions_status_and_a_finished_one_keeps_its_own() {
    let s = execution(
        "interrupted",
        vec![attempt(None, "running"), attempt(Some(5_000), "finished")],
    );
    let projects = nodes::projects(&[run("/p", false, vec![s])]);
    let tasks = &projects[0].children[0].children[0].children[0].children;
    assert_eq!(tasks[0].status, "interrupted");
    assert!(
        tasks[0].label.ends_with("1m 00s last observed"),
        "{}",
        tasks[0].label
    );
    assert_eq!(tasks[1].status, "finished");
}

#[test]
fn a_watching_reader_rereads_a_record_that_changed() {
    let d = tempfile::tempdir().unwrap();
    let write = |verdict: &str| {
        let r = serde_json::json!({"schemaVersion":1, "kind":"workflow", "name":"review",
            "ts":"2026-11-30T10-00-00Z", "runtime":"claude-code", "project":"/p", "verdict":verdict});
        std::fs::write(d.path().join("r.json"), r.to_string()).unwrap();
    };
    let selection = Selection {
        project: None,
        active: false,
        history: false,
        limit: 10,
        offset: 0,
    };
    let mut reader = Reader::new(d.path().to_path_buf(), selection);
    write("Approve");
    assert_eq!(
        reader.load().unwrap().runs[0].verdict.as_deref(),
        Some("Approve")
    );
    write("Block-changed");
    assert_eq!(
        reader.load().unwrap().runs[0].verdict.as_deref(),
        Some("Block-changed")
    );
}

#[test]
fn the_requested_model_is_never_shown_as_the_one_that_ran() {
    let mut requested_only = attempt(Some(5_000), "finished");
    requested_only.model = Some("req/model".into());
    let mut observed = requested_only.clone();
    observed.id = "other".into();
    observed.actual_agent = Some("reader".into());
    observed.actual_models = vec!["host/actual".into()];
    observed.identity_source = Some("pi.message_end".into());
    let s = execution("finished", vec![requested_only, observed]);
    let projects = nodes::projects(&[run("/p", false, vec![s])]);
    let tasks = &projects[0].children[0].children[0].children[0].children;
    let label = |id: &str| {
        tasks
            .iter()
            .find(|t| t.key.contains(id))
            .unwrap()
            .label
            .clone()
    };
    let unknown = label(":lint:");
    assert!(
        unknown.contains("agent=unknown · model=unknown"),
        "{unknown}"
    );
    assert!(
        unknown.contains("requested agent=review-task model=req/model"),
        "{unknown}"
    );
    let seen = label(":other:");
    assert!(seen.contains("agent=reader · model=host/actual"), "{seen}");
    let detail = &tasks
        .iter()
        .find(|t| t.key.contains(":other:"))
        .unwrap()
        .detail;
    assert!(
        detail.contains("Identity source: pi.message_end"),
        "{detail}"
    );
}
