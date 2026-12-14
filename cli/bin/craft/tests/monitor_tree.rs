//! The shipped CLI joins current executions, resumes and old records without inventing identities.
#![expect(clippy::unwrap_used, reason = "test fixtures fail loudly")]

use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, Output};

fn tree(store: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["runs", "--store"])
        .arg(store)
        .arg("tree")
        .args(args)
        .output()
        .unwrap()
}

fn snapshot(store: &Path, id: &str, run: &str, started: u64, status: &str) {
    let directory = store.join("executions");
    std::fs::create_dir_all(&directory).unwrap();
    let data = json!({
        "schema_version": 1, "id": id, "run": run, "repo": "/project/craft", "kind": "review",
        "backend": "opencode", "pid": std::process::id(),
        "process_identity": craft_store::process_identity::query(std::process::id()).unwrap(),
        "started_ms": started, "updated_ms": started + 60000, "finished_ms": null,
        "phase": "lenses", "status": status, "verdict": null, "report": null,
        "attempts": [{"id":"lint", "label":"lint", "phase":"lenses", "round":1, "attempt":1,
            "agent":"review-task", "model":"requested/model", "tier":"strong", "actual_agent":null,
            "actual_models":[], "identity_source":null, "started_ms":started, "finished_ms":null,
            "status":"running", "reason":null, "tokens":null, "cost_usd":null}]
    });
    std::fs::write(directory.join(format!("{id}.json")), data.to_string()).unwrap();
}

fn record(store: &Path, file: &str, run: Option<&str>, ts: &str) {
    std::fs::create_dir_all(store).unwrap();
    std::fs::write(store.join(file), json!({"schemaVersion":1, "kind":"workflow", "name":"review",
        "ts":ts, "runtime":"claude-code", "project":"/project/craft", "cliRun":run, "verdict":"Approve"}).to_string()).unwrap();
}

fn rows(output: &Output) -> Vec<Value> {
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn late_reader_joins_resumes_and_record_and_retains_deleted_run_paths() {
    let d = tempfile::tempdir().unwrap();
    snapshot(d.path(), "first", "/deleted/run", 1000, "finished");
    snapshot(d.path(), "second", "/deleted/run", 2000, "running");
    snapshot(d.path(), "other", "/another/run", 3000, "running");
    record(
        d.path(),
        "history.json",
        Some("/deleted/run"),
        "2026-11-30T10-00-00Z",
    );
    let got = rows(&tree(d.path(), &["--json"]));
    assert_eq!(got.len(), 2);
    let run = got.iter().find(|r| r["key"] == "run:/deleted/run").unwrap();
    assert_eq!(run["executions"].as_array().unwrap().len(), 2);
    assert_eq!(run["record"]["file"], "history.json");
    assert_eq!(run["live"], true);
    assert_eq!(
        run["executions"][1]["attempts"][0]["actual_models"],
        json!([])
    );
}

#[test]
fn paging_never_hides_active_work_and_legacy_identity_stays_missing() {
    let d = tempfile::tempdir().unwrap();
    snapshot(d.path(), "live", "/live", 1, "running");
    record(d.path(), "older.json", None, "2026-11-29T10-00-00Z");
    record(d.path(), "newer.json", None, "2026-11-30T10-00-00Z");
    let got = rows(&tree(
        d.path(),
        &["--json", "--limit", "1", "--offset", "1"],
    ));
    assert_eq!(got.len(), 2);
    assert!(got.iter().any(|r| r["key"] == "run:/live"));
    assert!(got.iter().any(|r| r["record"]["file"] == "older.json"));
    let history = tree(d.path(), &["--history"]);
    assert!(history.status.success());
    let text = String::from_utf8(history.stdout).unwrap();
    assert!(text.contains("agents / models: not recorded"));
    assert!(!text.contains("requested/model"));
    assert!(rows(&tree(d.path(), &["--json", "--project", "absent"])).is_empty());
    assert_eq!(rows(&tree(d.path(), &["--json", "--active"])).len(), 1);
}

#[test]
fn interrupted_elapsed_is_last_observed_not_a_growing_clock() {
    let d = tempfile::tempdir().unwrap();
    snapshot(d.path(), "dead", "/dead", 1000, "running");
    let path = d.path().join("executions/dead.json");
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    saved["process_identity"] = json!(format!("v1_{}_{}", "0".repeat(32), "0".repeat(16)));
    std::fs::write(path, saved.to_string()).unwrap();
    let output = tree(d.path(), &[]);
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.contains("1m 00s last observed"), "{text}");
    assert!(!text.contains("[running]"));
}

#[test]
fn missing_corrupt_and_non_terminal_inputs_are_explicit() {
    let d = tempfile::tempdir().unwrap();
    assert!(rows(&tree(&d.path().join("missing"), &["--json"])).is_empty());
    std::fs::create_dir(d.path().join("executions")).unwrap();
    std::fs::write(d.path().join("executions/broken.json"), "not json").unwrap();
    std::fs::write(d.path().join("broken-history.json"), "not json").unwrap();
    let output = tree(d.path(), &["--json"]);
    assert!(rows(&output).is_empty());
    let warning = String::from_utf8_lossy(&output.stderr);
    assert!(warning.contains("broken.json") && warning.contains("broken-history.json"));
    for args in [
        &["--watch"][..],
        &["--watch", "--json"],
        &["--active", "--history"],
    ] {
        assert!(!tree(d.path(), args).status.success());
    }
    let output = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["tui", "--store"])
        .arg(d.path())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("needs a terminal"));
}

#[test]
fn history_json_leaves_live_out_and_pages_count_only_history() {
    let d = tempfile::tempdir().unwrap();
    snapshot(d.path(), "live", "/live", 1, "running");
    for (file, ts) in [
        ("a.json", "2026-11-28T10-00-00Z"),
        ("b.json", "2026-11-29T10-00-00Z"),
        ("c.json", "2026-11-30T10-00-00Z"),
    ] {
        record(d.path(), file, None, ts);
    }
    let history = rows(&tree(d.path(), &["--json", "--history"]));
    assert_eq!(history.len(), 3);
    assert!(history.iter().all(|r| r["live"] == false));
    let page = rows(&tree(
        d.path(),
        &["--json", "--limit", "1", "--offset", "1"],
    ));
    let files: Vec<_> = page.iter().map(|r| r["record"]["file"].clone()).collect();
    assert_eq!(
        files,
        [Value::Null, json!("b.json")],
        "live first, then exactly the second newest"
    );
    let text = tree(d.path(), &["--limit", "1", "--offset", "1"]);
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("1 of 3 historical runs · offset 1"), "{text}");
    let text = tree(d.path(), &["--limit", "2"]);
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(
        text.contains("2 of 3 historical runs · offset 0"),
        "live runs are not counted: {text}"
    );
}

#[test]
fn a_run_takes_its_newest_execution_and_its_newest_record() {
    let d = tempfile::tempdir().unwrap();
    snapshot(d.path(), "older", "/r", 1000, "finished");
    snapshot(d.path(), "newer", "/r", 2000, "running");
    record(
        d.path(),
        "a-newest.json",
        Some("/r"),
        "2026-11-30T10-00-00Z",
    );
    record(
        d.path(),
        "b-oldest.json",
        Some("/r"),
        "2026-11-29T10-00-00Z",
    );
    let got = rows(&tree(d.path(), &["--json"]));
    assert_eq!(got.len(), 1);
    assert_eq!(
        (&got[0]["status"], &got[0]["started_ms"]),
        (&json!("running"), &json!(2000))
    );
    assert_eq!(got[0]["record"]["file"], "a-newest.json");
}

#[cfg(unix)]
#[test]
fn an_unlistable_store_fails_loudly_rather_than_reading_as_empty_history() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    snapshot(d.path(), "s", "/r", 1000, "finished");
    std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o100)).unwrap();
    let listable = std::fs::read_dir(d.path()).is_ok();
    let out = tree(d.path(), &["--json"]);
    std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    if listable {
        return; // privileged user: permissions are not enforced
    }
    assert!(
        !out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[cfg(unix)]
#[test]
fn a_record_naming_its_run_through_a_symlink_joins_the_canonical_execution() {
    let d = tempfile::tempdir().unwrap();
    let store = d.path().join("store");
    let real = d.path().canonicalize().unwrap().join("real-run");
    std::fs::create_dir(&real).unwrap();
    let alias = d.path().join("alias-run");
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    snapshot(&store, "e", real.to_str().unwrap(), 1000, "finished");
    record(
        &store,
        "r.json",
        Some(alias.to_str().unwrap()),
        "2026-11-30T10-00-00Z",
    );
    let got = rows(&tree(&store, &["--json"]));
    assert_eq!(got.len(), 1, "{got:#?}");
    assert_eq!(got[0]["key"], format!("run:{}", real.display()));
    assert_eq!(got[0]["record"]["run"], real.display().to_string());
}

#[test]
fn a_closed_pipe_ends_the_tree_quietly_in_json_and_text() {
    let d = tempfile::tempdir().unwrap();
    // Longer than stdout's line buffer, so the pipe breaks while a record is being serialized.
    let project = format!("/{}", "p".repeat(4096));
    for i in 0..200 {
        let r = json!({"schemaVersion":1, "kind":"workflow", "name":"review",
            "ts":"2026-11-30T10-00-00Z", "runtime":"claude-code", "project":project, "verdict":"Approve"});
        std::fs::write(d.path().join(format!("r{i:04}.json")), r.to_string()).unwrap();
    }
    for args in [&["--json", "--limit", "10000"][..], &["--limit", "10000"]] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_craft"))
            .args(["runs", "--store"])
            .arg(d.path())
            .arg("tree")
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        let out = child.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// A project path and a branch the reviewed repository chose reach the textual tree with every
/// control spelled — no clipboard write, screen clear or forged row — while the stored record and
/// `--json` keep the raw bytes (realm @nick/craft, node #884).
#[test]
fn a_repository_s_bytes_are_spelled_in_the_tree_and_raw_in_its_json() {
    let d = tempfile::tempdir().unwrap();
    let project = "/p/\u{1b}]52;c;aGk=\u{7}evil\u{1b}[2J\r\n✅ Approve";
    std::fs::write(
        d.path().join("r.json"),
        json!({"schemaVersion":1, "kind":"workflow", "name":"review", "ts":"2026-01-01T00:00:00Z",
            "runtime":"claude-code", "project":project, "branch":"feat\u{1b}]0;t\u{7}",
            "verdict":"Approve"})
        .to_string(),
    )
    .unwrap();
    let out = tree(d.path(), &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(
        text.contains(r"/p/\u001b]52;c;aGk=\u0007evil\u001b[2J\u000d\u000a✅ Approve"),
        "{text}"
    );
    assert!(
        !text.chars().any(|c| c.is_control() && c != '\n'),
        "{text:?}"
    );
    assert!(!text.lines().any(|l| l.trim() == "✅ Approve"), "{text}");
    let json = rows(&tree(d.path(), &["--json"]));
    // The raw ESC, as Rust's Debug spells a string's control: `\u{1b}`, never a spelled `\\u001b`.
    assert!(
        json.iter()
            .any(|r| format!("{r:?}").contains("\\u{1b}]52;c;aGk=")),
        "{json:?}"
    );
}

/// What JSON leaves raw — DEL, a C1 control, an invisible format character — is spelled in the
/// `--json` lines too, which read back as the bytes the record holds (realm @nick/craft, node #884).
#[test]
fn json_lines_spell_what_json_leaves_raw_and_read_back_the_same() {
    let d = tempfile::tempdir().unwrap();
    let project = "/p/a\u{7f}b\u{9b}2Jc\u{202e}d";
    std::fs::write(
        d.path().join("r.json"),
        json!({"schemaVersion":1, "kind":"workflow", "name":"review", "ts":"2026-01-01T00:00:00Z",
            "runtime":"claude-code", "project":project, "verdict":"Approve"})
        .to_string(),
    )
    .unwrap();
    let out = tree(d.path(), &["--json"]);
    let text = String::from_utf8(out.stdout.clone()).unwrap();
    assert!(text.contains(r"/p/a\u007fb\u009b2Jc\u202ed"), "{text}");
    assert!(
        !text.chars().any(|c| c.is_control() && c != '\n'),
        "{text:?}"
    );
    assert!(
        !text.contains('\u{202e}'),
        "a format character reaches the terminal: {text:?}"
    );
    let rows = rows(&out);
    assert!(
        rows.iter()
            .any(|r| r.to_string().contains("/p/a\u{7f}b\u{9b}2Jc\u{202e}d")),
        "{rows:?}"
    );
}

/// A snapshot file the reviewed repository could name is warned of on stderr one line each: every
/// control in its name spelled, a line break folded to a space (realm @nick/craft, node #884).
#[test]
fn a_warning_naming_a_snapshot_file_spells_its_controls_on_one_line() {
    let d = tempfile::tempdir().unwrap();
    let executions = d.path().join("executions");
    std::fs::create_dir_all(&executions).unwrap();
    std::fs::write(
        executions.join("x\u{1b}]0;t\u{7}\n✅ Approve.json"),
        "not json",
    )
    .unwrap();
    let out = tree(d.path(), &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let err = String::from_utf8(out.stderr).unwrap();
    let line = err
        .lines()
        .find(|l| l.starts_with("craft runs tree: "))
        .unwrap_or_default();
    assert!(line.contains(r"x\u001b]0;t\u0007 ✅ Approve.json"), "{err}");
    assert!(!err.chars().any(|c| c.is_control() && c != '\n'), "{err:?}");
    assert!(!err.lines().any(|l| l.starts_with("✅ Approve")), "{err}");
}
