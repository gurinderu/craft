use std::path::Path;
use std::process::Command;

use serde_json::Value;

use super::{audit_fixture, triage_fixture};

fn joined(store: &Path, run: &Path, invocations: usize) {
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["runs", "--store"])
        .arg(store)
        .args(["tree", "--json"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let rows: Vec<Value> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(
        rows.len(),
        1,
        "one run, not separate history records: {rows:#?}"
    );
    let path = run.canonicalize().unwrap().display().to_string();
    let row = &rows[0];
    assert_eq!(row["key"], format!("run:{path}"));
    assert_eq!(row["executions"].as_array().unwrap().len(), invocations);
    assert_eq!(row["record"]["run"], path);
    let record: Value = serde_json::from_slice(
        &std::fs::read(store.join(row["record"]["file"].as_str().unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(record["cliRun"], path);
}

#[test]
fn native_audit_completed_and_resumed_passes_join_their_filed_records() {
    let b = audit_fixture::Bench::new();
    b.expect(
        &b.start_with("codex", "ok", &["--lens-agents", "1", "--no-gate"]),
        1,
    );
    let mut invocations = 1;
    loop {
        assert!(invocations < 20, "audit never finishes");
        let out = b.resume("codex", "ok");
        invocations += 1;
        if out.status.code() == Some(0) {
            break;
        }
        b.expect(&out, 1);
    }
    assert!(b.index().len() > 1, "each audit pass filed a record");
    joined(&b.path("home/.craft/runs"), &b.path("run"), invocations);
}

#[test]
fn native_triage_completed_and_resumed_run_joins_its_filed_record() {
    let b = triage_fixture::Bench::new();
    b.expect(&b.start("codex", "ok"), 0);
    b.expect(&b.resume("codex", "ok"), 0);
    assert_eq!(b.index().len(), 1);
    joined(&b.path("home/.craft/runs"), &b.path("run"), 2);
}

#[cfg(unix)]
#[test]
fn native_filing_and_snapshot_resolve_the_same_symlinked_run_identity() {
    let b = triage_fixture::Bench::new();
    std::fs::create_dir(b.path("run")).unwrap();
    std::os::unix::fs::symlink(b.path("run"), b.path("alias")).unwrap();
    let out = b
        .command("codex", "ok")
        .arg("--repo")
        .arg(b.path("repo"))
        .arg("--report")
        .arg(b.path("report.md"))
        .arg("--run-dir")
        .arg(b.path("alias"))
        .output()
        .unwrap();
    b.expect(&out, 0);
    b.expect(&b.resume("codex", "ok"), 0);
    joined(&b.path("home/.craft/runs"), &b.path("run"), 2);
}
