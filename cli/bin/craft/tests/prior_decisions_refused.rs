//! CLI `--prior-decisions <file>` fails loud with exit 2 before spawning a host or creating a
//! run when the file is unreadable or fails `validate_prior_decisions`, while valid lists succeed
//! and `--engine-args` keeps soft refusal (#218).
#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test loudly"
)]

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn git(dir: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .output()
        .unwrap();
    assert!(ok.status.success(), "git {args:?}");
}

fn repo(tmp: &Path) -> PathBuf {
    let code = tmp.join("repo");
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(&code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "init"]);
    git(&code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 2 }\n").unwrap();
    git(&code, &["add", "."]);
    git(&code, &["commit", "-qm", "feat: update"]);
    code
}

fn craft_cmd(tmp: &Path, code: &Path, run: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .arg("--cwd")
        .arg(code)
        .arg("--run-dir")
        .arg(run)
        .env("HOME", tmp)
        .env("CRAFT_CODE_GRAPH", "")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn review_run_refuses_malformed_or_missing_prior_decisions_before_host() {
    let tmp = tempfile::tempdir().unwrap();
    let code = repo(tmp.path());
    let not_array = tmp.path().join("obj.json");
    std::fs::write(&not_array, r#"{"kind":"decision"}"#).unwrap();
    let missing_reason = tmp.path().join("bad-item.json");
    std::fs::write(
        &missing_reason,
        r#"[{"id":"d1","kind":"decision","title":"t","scope":"."}]"#,
    )
    .unwrap();
    let dupes = tmp.path().join("dupes.json");
    std::fs::write(
        &dupes,
        r#"[{"id":"d1","kind":"decision","title":"a","reason":"r","scope":"."},{"id":"d1","kind":"decision","title":"b","reason":"r","scope":"."}]"#,
    )
    .unwrap();
    let missing_file = tmp.path().join("no-such-file.json");

    for (path, expected) in [
        (&not_array, "must be a JSON array"),
        (&missing_reason, "--prior-decisions #0"),
        (&dupes, "repeats an id already given"),
        (&missing_file, "--prior-decisions could not be read"),
    ] {
        let run = tmp.path().join("run");
        let out = craft_cmd(
            tmp.path(),
            &code,
            &run,
            &[
                "review",
                "run",
                "--backend",
                "codex",
                "--no-gate",
                "--host-bin",
                "/nonexistent/codex",
                "--prior-decisions",
                path.to_str().unwrap(),
            ],
        );
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(out.status.code(), Some(2), "{path:?}: {stdout}");
        assert!(
            stdout.contains(expected) && stdout.contains("Nothing ran."),
            "{path:?}: {stdout}"
        );
        assert!(!run.exists(), "no run created for {path:?}");
    }
}

#[test]
fn review_start_refuses_malformed_cli_prior_decisions_and_accepts_valid() {
    let tmp = tempfile::tempdir().unwrap();
    let code = repo(tmp.path());

    let bad = tmp.path().join("bad.json");
    std::fs::write(&bad, r#"[{"id":"d1","kind":"decision","scope":"."}]"#).unwrap();
    let bad_run = tmp.path().join("bad-run");
    let out = craft_cmd(
        tmp.path(),
        &code,
        &bad_run,
        &[
            "review",
            "start",
            "--no-recall",
            "--no-gate",
            "--depth",
            "light",
            "--prior-decisions",
            bad.to_str().unwrap(),
        ],
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(stderr.contains("invalid --prior-decisions"), "{stderr}");
    assert!(stderr.contains("--prior-decisions #0"), "{stderr}");
    assert!(out.stdout.is_empty());
    assert!(!bad_run.exists());

    let good = tmp.path().join("good.json");
    std::fs::write(
        &good,
        r#"[{"id":"decision-ok","kind":"decision","title":"t","reason":"r","scope":"src"}]"#,
    )
    .unwrap();
    let good_run = tmp.path().join("good-run");
    let out = craft_cmd(
        tmp.path(),
        &code,
        &good_run,
        &[
            "review",
            "start",
            "--no-recall",
            "--no-gate",
            "--depth",
            "light",
            "--prior-decisions",
            good.to_str().unwrap(),
        ],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let state = std::fs::read_to_string(good_run.join("state.json")).unwrap();
    assert!(state.contains("decision-ok"), "{state}");
}

#[test]
fn review_start_engine_args_preserves_soft_refusal() {
    let tmp = tempfile::tempdir().unwrap();
    let code = repo(tmp.path());
    let engine = tmp.path().join("engine.json");
    std::fs::write(
        &engine,
        serde_json::json!({
            "repo": code.display().to_string(),
            "depth": "light",
            "gate": false,
            "_recalled": true,
            "priorDecisions": {"not": "an array"}
        })
        .to_string(),
    )
    .unwrap();
    let soft_run = tmp.path().join("soft-run");
    let out = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(["review", "start", "--engine-args"])
        .arg(&engine)
        .arg("--run-dir")
        .arg(&soft_run)
        .env("HOME", tmp.path())
        .env("CRAFT_CODE_GRAPH", "")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "engine-args must keep soft refusal: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let state: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(soft_run.join("state.json")).unwrap())
            .unwrap();
    assert!(
        state["memory"]["refused"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r.as_str().is_some_and(|s| s.contains("not a list"))),
        "{}",
        state["memory"]
    );
}

#[test]
fn audit_and_triage_cli_refuse_malformed_prior_decisions_with_exit_2() {
    let tmp = tempfile::tempdir().unwrap();
    let code = repo(tmp.path());
    let bad = tmp.path().join("bad.json");
    std::fs::write(&bad, r#"{"not":"a list"}"#).unwrap();
    let bad = bad.to_str().unwrap();

    let cases: [(&str, Vec<&str>, bool); 4] = [
        (
            "audit-start",
            vec![
                "audit",
                "start",
                "--no-gate",
                "--no-dimensions",
                "--no-recall",
                "--prior-decisions",
                bad,
            ],
            false,
        ),
        (
            "audit-run",
            vec![
                "audit",
                "run",
                "--backend",
                "codex",
                "--host-bin",
                "/nonexistent/codex",
                "--no-gate",
                "--no-dimensions",
                "--no-recall",
                "--prior-decisions",
                bad,
            ],
            true,
        ),
        (
            "triage-start",
            vec![
                "triage",
                "start",
                "--report",
                "/r.md",
                "--no-recall",
                "--prior-decisions",
                bad,
            ],
            false,
        ),
        (
            "triage-run",
            vec![
                "triage",
                "run",
                "--backend",
                "codex",
                "--host-bin",
                "/nonexistent/codex",
                "--report",
                "/r.md",
                "--no-recall",
                "--prior-decisions",
                bad,
            ],
            true,
        ),
    ];

    for (name, args, on_stdout) in cases {
        let run = tmp.path().join(name);
        let out = craft_cmd(tmp.path(), &code, &run, &args);
        let text = String::from_utf8_lossy(if on_stdout { &out.stdout } else { &out.stderr });
        assert_eq!(out.status.code(), Some(2), "{name}: {text}");
        assert!(text.contains("must be a JSON array"), "{name}: {text}");
        assert!(!run.exists(), "{name}: no run created");
    }
}

fn craft_cmd_stdin(tmp: &Path, code: &Path, run: &Path, args: &[&str], body: &str) -> Output {
    use std::io::Write;
    let mut child = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .arg("--cwd")
        .arg(code)
        .arg("--run-dir")
        .arg(run)
        .env("HOME", tmp)
        .env("CRAFT_CODE_GRAPH", "")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(body.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn review_run_and_start_refuse_malformed_stdin_prior_decisions_without_hanging() {
    let tmp = tempfile::tempdir().unwrap();
    let code = repo(tmp.path());
    let run_args = [
        "review",
        "run",
        "--backend",
        "codex",
        "--no-gate",
        "--host-bin",
        "/nonexistent/codex",
        "--prior-decisions",
        "-",
    ];
    let start_args = [
        "review",
        "start",
        "--no-recall",
        "--no-gate",
        "--depth",
        "light",
        "--prior-decisions",
        "-",
    ];

    for (name, args, body, expected, on_stdout) in [
        (
            "run-non-array",
            &run_args[..],
            r#"{"kind":"decision"}"#,
            "must be a JSON array",
            true,
        ),
        (
            "run-bad-json",
            &run_args[..],
            "{bad-json",
            "--prior-decisions could not be read",
            true,
        ),
        (
            "start-non-array",
            &start_args[..],
            r#"{"kind":"decision"}"#,
            "must be a JSON array",
            false,
        ),
        (
            "start-bad-json",
            &start_args[..],
            "{bad-json",
            "--prior-decisions could not be read",
            false,
        ),
    ] {
        let run = tmp.path().join(name);
        let out = craft_cmd_stdin(tmp.path(), &code, &run, args, body);
        let text = String::from_utf8_lossy(if on_stdout { &out.stdout } else { &out.stderr });
        assert_eq!(out.status.code(), Some(2), "{name}: {text}");
        assert!(text.contains(expected), "{name}: {text}");
        if on_stdout {
            assert!(text.contains("Nothing ran."), "{name}: {text}");
        }
        assert!(!run.exists(), "{name}: no run created");
    }
}
