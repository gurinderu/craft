//! A recall agent that could not reach the pinned backend — on OpenCode the read-only agent has no
//! MCP tools — read nothing: its memory is not read, never none, and the launcher's records it
//! applied instead are counted (realm @nick/craft, node #203).

use serde_json::{Value, json};

/// The answer a recall agent gives when the pinned backend is unavailable to it, as the recall
/// prompt asks it to word it.
fn unreachable() -> Value {
    json!({
        "backend": "none", "why": "pinned backend unavailable: mcp iskron (no such server in this session)",
        "decisions": [], "questions": [], "rules": []
    })
}

/// A launcher's record, in the priorDecisions shape.
fn passed() -> Value {
    json!([{"kind": "decision", "title": "needless clone", "body": "kept on purpose", "scope": "src/lib.rs", "status": "active", "date": "2026-05-01"}])
}

#[test]
fn a_pinned_backend_the_recall_could_not_reach_reads_as_not_read_naming_no_records_given() {
    let r = super::recall::read(Some(&unreachable()), 0, 0);
    assert_eq!(
        r.source.pinned_unavailable.as_deref(),
        Some("pinned backend unavailable: mcp iskron (no such server in this session)")
    );
    let m = super::merge::merge(r, None, &[]);
    assert_eq!(
        m.source.line(),
        "memory: not read — pinned backend unavailable: mcp iskron (no such server in this session) (backend none)"
    );
    assert_eq!(
        m.source.degraded_notes(),
        [
            "memory: not read — the recall agent could not reach the pinned backend (pinned backend unavailable: mcp iskron (no such server in this session)); the launcher passed no records (prior decisions: 0), so none of the project's decisions or rules were applied"
        ]
    );
    assert_eq!(
        m.source.record()["pinnedUnavailable"],
        "pinned backend unavailable: mcp iskron (no such server in this session)"
    );
}

#[test]
fn the_launchers_records_applied_in_its_place_are_counted_beside_it() {
    let list = passed();
    let m = super::merge::merge(
        super::recall::read(Some(&unreachable()), 0, 0),
        Some(&list),
        &["src/lib.rs".into()],
    );
    assert_eq!(m.decisions.len(), 1);
    assert!(
        m.source
            .line()
            .starts_with("memory: not read — pinned backend unavailable: "),
        "{}",
        m.source.line()
    );
    assert_eq!(
        m.source.degraded_notes(),
        [
            "memory: not read — the recall agent could not reach the pinned backend (pinned backend unavailable: mcp iskron (no such server in this session)); only the 1 record(s) the launcher passed (prior decisions) were applied, less any the store's inactive records held back"
        ]
    );
}

#[test]
fn only_an_empty_answer_whose_why_opens_so_is_unreachable() {
    let mut found = unreachable();
    found["decisions"] = passed();
    let r = super::recall::read(Some(&found), 0, 0);
    assert!(r.source.pinned_unavailable.is_none(), "records were read");
    let mut clean = unreachable();
    clean["why"] = json!("craft-memory: mcp iskron — no record for these paths");
    let r = super::recall::read(Some(&clean), 0, 0);
    assert!(r.source.pinned_unavailable.is_none());
    assert!(r.source.degraded_notes().is_empty());
    assert!(r.source.line().starts_with("memory: none — "));
}
