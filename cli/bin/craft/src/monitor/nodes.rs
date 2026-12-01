//! Projection shared by the textual tree and interactive screen.

use std::collections::BTreeMap;
use std::path::PathBuf;

use craft_store::monitor::Snapshot;
use craft_tui::dashboard::Node;

use super::attempt::{attempt, elapsed};
use super::reader::Run;

pub(super) fn projects(runs: &[Run]) -> Vec<Node> {
    let mut groups = BTreeMap::<&str, Vec<Node>>::new();
    for run in runs {
        groups.entry(&run.repo).or_default().push(run_node(run));
    }
    groups
        .into_iter()
        .map(|(repo, children)| Node {
            key: format!("project:{repo}"),
            label: if repo.is_empty() {
                "(project not recorded)".into()
            } else {
                repo.into()
            },
            detail: repo.into(),
            live: children.iter().any(|r| r.live),
            children,
            ..Node::default()
        })
        .collect()
}

fn run_node(run: &Run) -> Node {
    let id = run
        .executions
        .last()
        .and_then(|s| s.run.as_deref())
        .or_else(|| run.record.as_ref().and_then(|r| r.run.as_deref()))
        .and_then(|p| std::path::Path::new(p).file_name())
        .map_or_else(|| run.key.clone(), |p| p.to_string_lossy().into_owned());
    let date = craft_store::time::iso(i64::try_from(run.started_ms).unwrap_or(i64::MAX));
    let label = format!(
        "{} {} [{}] {} {} {}",
        run.kind,
        id,
        run.status,
        run.backend,
        date,
        run.verdict.as_deref().unwrap_or("")
    );
    let mut detail = format!("{label}\nProject: {}\nIdentity: {}", run.repo, run.key);
    if let Some(record) = &run.record {
        detail.push_str(&format!("\nStore record: {}", record.file));
    }
    let children = if run.executions.is_empty() {
        detail.push_str("\nAgents and models: not recorded by this version");
        vec![Node {
            key: format!("{}:legacy", run.key),
            label: "agents / models: not recorded".into(),
            detail: detail.clone(),
            ..Node::default()
        }]
    } else {
        run.executions.iter().map(execution).collect()
    };
    Node {
        key: run.key.clone(),
        label,
        detail,
        status: run.status.clone(),
        live: run.live,
        report: run
            .executions
            .last()
            .and_then(|s| s.report.as_ref())
            .map(PathBuf::from),
        children,
    }
}

fn execution(s: &Snapshot) -> Node {
    let key = format!("execution:{}", s.id);
    let mut phases = BTreeMap::<String, Vec<Node>>::new();
    for a in &s.attempts {
        phases
            .entry(format!("{:03} {}", a.round, a.phase))
            .or_default()
            .push(attempt(&key, a, s));
    }
    if phases.is_empty() {
        phases.insert(s.phase.clone(), Vec::new());
    }
    let label = format!(
        "{} · {} · [{}] · {} · {}",
        s.id,
        s.backend,
        s.status,
        s.phase,
        elapsed(s.started_ms, s.finished_ms, s)
    );
    let detail = format!(
        "{label}\nRun: {}\nPID: {}\nProcess identity: {}\nUpdated: {}\nReport: {}\nVerdict: {}",
        s.run.as_deref().unwrap_or("not allocated yet"),
        s.pid,
        s.process_identity.as_deref().unwrap_or("unknown"),
        craft_store::time::iso(i64::try_from(s.updated_ms).unwrap_or(i64::MAX)),
        s.report.as_deref().unwrap_or("not recorded"),
        s.verdict.as_deref().unwrap_or("not recorded")
    );
    let children = phases
        .into_iter()
        .map(|(name, children)| Node {
            key: format!("{key}:phase:{name}"),
            label: name,
            children,
            ..Node::default()
        })
        .collect();
    Node {
        key,
        label,
        detail,
        status: s.status.clone(),
        live: matches!(s.status.as_str(), "running" | "starting" | "unknown"),
        report: s.report.as_ref().map(PathBuf::from),
        children,
    }
}
