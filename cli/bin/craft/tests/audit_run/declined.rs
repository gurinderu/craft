#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! `craft audit run --run` over a run whose state is of a format this craft does not read, through
//! the real binary: the command reads the audited repository from that state before any step, so
//! it refuses the run as an argument (exit 2) — nothing ran, nothing more is filed, the run is not
//! marked, and no resume that would fail the same way is offered. A resume the binary's step
//! refuses — an audit cut during its gate — is answered as refused in `gate_stop.rs`.
use super::fixture::Bench;

#[test]
fn an_audit_run_over_a_state_of_another_format_is_refused_before_any_step() {
    let b = Bench::new();
    b.expect(&b.start("codex", "limit"), 1);
    let run = b.path("run");
    let state = run.join("state.json");
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&state).unwrap()).unwrap();
    v["version"] = serde_json::json!(999);
    std::fs::write(&state, v.to_string()).unwrap();
    let filed = b.index();
    let out = b.resume("codex", "ok");
    b.expect(&out, 2);
    let said = String::from_utf8_lossy(&out.stdout);
    for says in [
        "Audit refused: the audit state ",
        "is of format 999",
        "Nothing ran.",
    ] {
        assert!(said.contains(says), "{says}: {said}");
    }
    assert!(!said.contains("To resume it"), "{said}");
    assert_eq!(b.index(), filed, "nothing more filed");
    assert!(!craft_step::recovered::marked(&run), "not marked");
}
