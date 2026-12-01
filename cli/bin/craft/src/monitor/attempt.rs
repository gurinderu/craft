//! Attempt presentation retains the distinction between requested and host-observed identity.
use craft_store::monitor::{Attempt, Snapshot, now_ms};
use craft_tui::dashboard::Node;

pub(super) fn attempt(parent: &str, a: &Attempt, execution: &Snapshot) -> Node {
    let model = if a.actual_models.is_empty() {
        "unknown".into()
    } else {
        a.actual_models.join(", ")
    };
    let agent = a.actual_agent.as_deref().unwrap_or("unknown");
    let requested = format!(
        "requested agent={} model={} tier={}",
        a.agent.as_deref().unwrap_or("host default"),
        a.model.as_deref().unwrap_or("host default"),
        a.tier
    );
    let status = if a.finished_ms.is_none()
        && matches!(execution.status.as_str(), "interrupted" | "unknown")
    {
        &execution.status
    } else {
        &a.status
    };
    let label = format!(
        "{} #{} [{}] · agent={} · model={} · {} · {}",
        a.label,
        a.attempt,
        status,
        agent,
        model,
        requested,
        elapsed(a.started_ms, a.finished_ms, execution)
    );
    let detail = format!(
        "{label}\nTask: {}\nPhase: {}\nRound: {}\nIdentity source: {}\nTokens: {}\nCost USD: {}\nReason: {}",
        a.id,
        a.phase,
        a.round,
        a.identity_source
            .as_deref()
            .unwrap_or("not reported by host"),
        a.tokens
            .map_or_else(|| "not measured".into(), |n| n.to_string()),
        a.cost_usd
            .map_or_else(|| "not measured".into(), |n| format!("{n:.6}")),
        a.reason.as_deref().unwrap_or("—")
    );
    Node {
        key: format!("{parent}:task:{}:{}:{}", a.round, a.id, a.attempt),
        label,
        detail,
        status: status.into(),
        ..Node::default()
    }
}

pub(super) fn elapsed(start: u64, end: Option<u64>, execution: &Snapshot) -> String {
    let last_observed =
        end.is_none() && !matches!(execution.status.as_str(), "running" | "starting");
    let stop = end.unwrap_or_else(|| {
        if last_observed {
            execution.updated_ms
        } else {
            now_ms()
        }
    });
    let seconds = stop.saturating_sub(start) / 1000;
    format!(
        "{}m {:02}s{}",
        seconds / 60,
        seconds % 60,
        if last_observed { " last observed" } else { "" }
    )
}
