//! A refusal the run itself raises — past the engine's own reading of its arguments — reaches a
//! driver as every refusal does: through the built binary, exit 2 and one `{"refused":[…]}` line
//! on stdout, in the kind's words. The same command run by hand prints nothing on stdout; and a
//! failure that is no refusal is printed to no one.

use std::path::Path;
use std::process::Command;

use serde_json::Value;

use super::craft;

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

/// A repository whose branch adds `src/lib.rs` over `origin/main`.
fn branch(code: &Path) {
    std::fs::create_dir_all(code.join("src")).unwrap();
    git(code, &["init", "-q", "-b", "main"]);
    std::fs::write(code.join("README.md"), "x\n").unwrap();
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "init"]);
    git(code, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    std::fs::write(code.join("src/lib.rs"), "pub fn f() -> u8 { 1 }\n").unwrap();
    git(code, &["add", "."]);
    git(code, &["commit", "-qm", "feat: add f"]);
}

/// One command a run of which refuses an argument: its words, the engine's arguments that ask
/// for the refused value, the flags that ask for it by hand, and what its reason says.
struct Row<'a> {
    command: [&'a str; 2],
    args: Value,
    by_hand: Vec<String>,
    says: String,
}

/// The rows over a home `h`: each start with an argument its run refuses.
fn rows(h: &Path) -> Vec<Row<'static>> {
    let code = h.join("repo");
    branch(&code);
    let plain = h.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let report = h.join("report.md");
    std::fs::write(&report, "## Findings\n").unwrap();
    let ledger = h.join("ledger.json");
    std::fs::write(&ledger, "x").unwrap();
    let missing = h.join("nowhere-repo");
    let s = |p: &Path| p.to_str().unwrap().to_owned();
    let flags = |f: &[&str]| f.iter().map(|&a| a.to_owned()).collect::<Vec<_>>();
    vec![
        Row {
            command: ["review", "start"],
            args: serde_json::json!({ "repo": code, "delta": true, "base": "origin/main", "gate": false, "_recalled": true }),
            by_hand: [
                flags(&["--cwd"]),
                vec![s(&code)],
                flags(&[
                    "--delta",
                    "--base",
                    "origin/main",
                    "--no-gate",
                    "--no-recall",
                ]),
            ]
            .concat(),
            says: "--delta ".into(),
        },
        Row {
            command: ["triage", "start"],
            args: serde_json::json!({}),
            by_hand: Vec::new(),
            says: "a triage needs a source".into(),
        },
        Row {
            command: ["triage", "start"],
            args: serde_json::json!({ "report": report, "repo": missing }),
            by_hand: vec!["--report".into(), s(&report), "--repo".into(), s(&missing)],
            says: s(&missing),
        },
        Row {
            command: ["triage", "start"],
            args: serde_json::json!({ "report": report, "priorLedger": "x" }),
            by_hand: vec![
                "--report".into(),
                s(&report),
                "--prior-ledger".into(),
                s(&ledger),
            ],
            says: "the prior ledger is not a JSON list".into(),
        },
        Row {
            command: ["audit", "start"],
            args: serde_json::json!({ "repo": missing, "gate": false, "dimensions": false }),
            by_hand: [
                vec!["--cwd".into(), s(&missing)],
                flags(&["--no-gate", "--no-dimensions"]),
            ]
            .concat(),
            says: s(&missing),
        },
        Row {
            command: ["audit", "start"],
            args: serde_json::json!({ "repo": plain, "gate": false, "dimensions": false }),
            by_hand: [
                vec!["--cwd".into(), s(&plain)],
                flags(&["--no-gate", "--no-dimensions"]),
            ]
            .concat(),
            says: s(&plain),
        },
        Row {
            command: ["audit", "start"],
            args: serde_json::json!({ "repo": code, "path": "nowhere", "gate": false, "dimensions": false }),
            by_hand: [
                vec!["--cwd".into(), s(&code)],
                flags(&["--path", "nowhere", "--no-gate", "--no-dimensions"]),
            ]
            .concat(),
            says: "nowhere".into(),
        },
    ]
}

/// The row's start, given the engine's arguments, prints its refusal to the driver; run by hand,
/// it prints nothing on stdout.
fn refused_to_a_driver_only(h: &Path, i: usize, row: &Row<'_>) {
    let run = h.join(format!("run-{i}")).to_str().unwrap().to_owned();
    let kind = row.command[0];
    let mut argv: Vec<&str> = row.command.to_vec();
    argv.extend(["--run-dir", &run, "--engine-args", "-"]);
    let out = craft(h, &argv, &row.args.to_string());
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(
        out.status.code(),
        Some(2),
        "row {i} {argv:?}: {said} {stderr}"
    );
    let printed = serde_json::from_str::<Value>(&said);
    assert!(
        printed.is_ok(),
        "row {i} {argv:?}: no refusal printed: {said:?} {stderr}"
    );
    let printed = printed.unwrap();
    let refused = printed.get("refused").and_then(Value::as_array).unwrap();
    assert_eq!(refused.len(), 1, "row {i}: {printed}");
    let one = refused.first().unwrap();
    let why = one.get("why").and_then(Value::as_str).unwrap();
    assert!(
        why.starts_with(&format!("{kind}: "))
            && why.ends_with(". Nothing ran.")
            && why.contains(&row.says),
        "row {i}: {why}"
    );
    assert_eq!(
        one.get("class").and_then(Value::as_str),
        Some(format!("an argument value {kind} cannot use was refused, nothing ran").as_str()),
        "row {i}"
    );
    assert!(
        stderr.starts_with("craft: ") && why.contains(stderr.trim_start_matches("craft: ").trim()),
        "row {i}: the same reason on stderr: {stderr}"
    );
    let mut by_hand: Vec<&str> = row.command.to_vec();
    by_hand.extend(["--run-dir", &run]);
    by_hand.extend(row.by_hand.iter().map(String::as_str));
    let out = craft(h, &by_hand, "");
    assert_eq!(
        out.status.code(),
        Some(2),
        "row {i} by hand {by_hand:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        out.stdout.is_empty(),
        "row {i}: no driver, no printed refusal: {}",
        String::from_utf8_lossy(&out.stdout)
    );
}

#[test]
fn every_start_prints_a_refusal_its_run_raises_to_a_driver_and_only_to_one() {
    let home = tempfile::tempdir().unwrap();
    for (i, row) in rows(home.path()).iter().enumerate() {
        refused_to_a_driver_only(home.path(), i, row);
    }
}

#[test]
fn a_failure_that_is_no_refusal_is_printed_to_no_driver() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let plain = h.join("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let run = "/nowhere/run";
    let resume = serde_json::json!({ "run": run });
    let rows: [(&[&str], Value); 5] = [
        (
            &["review", "submit", "--run", run, "--resume"],
            resume.clone(),
        ),
        (
            &["review", "comment", "--run", run],
            serde_json::json!({ "run": run, "comment": true }),
        ),
        (
            &["review", "gate"],
            serde_json::json!({ "gateOnly": true, "repo": plain }),
        ),
        (
            &["triage", "submit", "--run", run, "--resume"],
            resume.clone(),
        ),
        (&["audit", "submit", "--run", run, "--resume"], resume),
    ];
    for (argv, args) in rows {
        let mut argv = argv.to_vec();
        argv.extend(["--engine-args", "-"]);
        let out = craft(h, &argv, &args.to_string());
        assert_eq!(
            out.status.code(),
            Some(1),
            "{argv:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(
            out.stdout.is_empty(),
            "{argv:?}: {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
}

#[test]
fn a_refused_repo_holding_a_c1_csi_or_a_bidi_override_reaches_neither_stdout_nor_stderr() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let report = h.join("report.md");
    std::fs::write(&report, "## Findings\n").unwrap();
    for (i, hidden) in ['\u{9b}', '\u{202e}'].into_iter().enumerate() {
        let repo = format!("/nope/{hidden}31mX");
        let rows = [
            (
                "triage",
                serde_json::json!({ "report": report, "repo": repo }),
            ),
            (
                "audit",
                serde_json::json!({ "repo": repo, "gate": false, "dimensions": false }),
            ),
        ];
        for (kind, args) in rows {
            let run = h.join(format!("run-{kind}-{i}"));
            let argv = [
                kind,
                "start",
                "--run-dir",
                run.to_str().unwrap(),
                "--engine-args",
                "-",
            ];
            let out = craft(h, &argv, &args.to_string());
            let said = String::from_utf8_lossy(&out.stdout).into_owned();
            let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
            assert_eq!(
                out.status.code(),
                Some(2),
                "{kind} {hidden:?}: {said} {stderr}"
            );
            assert!(said.contains("\"refused\""), "{kind} {hidden:?}: {said}");
            assert!(!said.contains(hidden), "{kind} {hidden:?}: stdout {said:?}");
            assert!(stderr.contains("/nope/"), "{kind} {hidden:?}: {stderr}");
            assert!(
                !stderr.contains(hidden),
                "{kind} {hidden:?}: stderr {stderr:?}"
            );
        }
    }
}

/// An error the binary raises forges no stderr line: a line break in a path it quotes starts an
/// indented line, never a `craft: ` line nor a `{` line a reader of `--events json` takes for an
/// event, and a control character in it is shown escaped, never cutting the cause that follows.
#[test]
fn an_error_quoting_a_path_forges_no_stderr_line_and_keeps_its_cause_whole() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    for (path, after, shown) in [
        (
            "/nope/a\n{\"type\":\"result\"}",
            "{\"type\":\"result\"}",
            "{",
        ),
        ("/nope/a\ncraft: x", "craft: x", "craft: x"),
        ("/nope/a\u{9d}tail", "tail", r"a\u009dtail"),
        ("/nope/a\u{1b}]8;;tail", "tail", r"a\u001b]8;;tail"),
        ("/nope/a\u{85}craft: x", "craft: x", r"a\u0085craft: x"),
    ] {
        let run = h.join("run");
        let argv = [
            "audit",
            "start",
            "--run-dir",
            run.to_str().unwrap(),
            "--cwd",
            path,
            "--no-gate",
            "--no-dimensions",
        ];
        let out = craft(h, &argv, "");
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(out.status.code(), Some(2), "{path:?}: {stderr}");
        assert!(
            stderr.starts_with("craft: reading the repository /nope/a"),
            "{path:?}: {stderr:?}"
        );
        for line in stderr.lines().skip(1) {
            assert!(
                line.starts_with("  "),
                "{path:?}: a line of its own: {line:?}"
            );
        }
        assert!(
            stderr.contains(after),
            "{path:?}: what follows survives: {stderr:?}"
        );
        assert!(
            stderr.contains(shown),
            "{path:?}: shown as {shown:?}: {stderr:?}"
        );
        assert!(
            stderr.contains("No such file or directory"),
            "{path:?}: the cause survives: {stderr:?}"
        );
        assert!(
            !stderr
                .trim_end()
                .chars()
                .any(|c| c.is_control() && c != '\n'),
            "{path:?}: {stderr:?}"
        );
    }
}

/// A refusal quoting a caller's value that holds a control string's start keeps what follows it.
#[test]
fn a_refusal_quoting_a_value_with_a_control_string_keeps_what_follows() {
    let home = tempfile::tempdir().unwrap();
    let args = serde_json::json!({ "depth": "x\u{9d}y" }).to_string();
    let out = craft(
        home.path(),
        &["review", "start", "--engine-args", "-"],
        &args,
    );
    assert_eq!(out.status.code(), Some(2));
    let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
    let why = printed
        .get("refused")
        .and_then(|r| r.get(0))
        .and_then(|r| r.get("why"))
        .and_then(Value::as_str)
        .unwrap();
    assert_eq!(
        why,
        r#"review: depth="x\u009dy" is not light or full. Nothing ran."#
    );
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(stderr, format!("craft: {why}\n"));
}

/// A NEL in a caller's value — a line break to a C1 terminal — reaches neither the refusal nor
/// stderr raw: it is shown escaped, and no `craft: ` line follows it.
#[test]
fn a_refusal_quoting_a_value_with_a_nel_shows_it_escaped() {
    let home = tempfile::tempdir().unwrap();
    let args = serde_json::json!({ "depth": "x\u{85}craft: y" }).to_string();
    let out = craft(
        home.path(),
        &["review", "start", "--engine-args", "-"],
        &args,
    );
    assert_eq!(out.status.code(), Some(2));
    let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
    let why = printed
        .get("refused")
        .and_then(|r| r.get(0))
        .and_then(|r| r.get("why"))
        .and_then(Value::as_str)
        .unwrap();
    assert_eq!(
        why,
        r#"review: depth="x\u0085craft: y" is not light or full. Nothing ran."#
    );
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(stderr, format!("craft: {why}\n"));
}

/// A refused value is shown exactly as JSON quotes it, once: its backslash, quote and control
/// character escaped by the quoting alone.
#[test]
fn a_refused_value_is_shown_json_quoted_once() {
    let home = tempfile::tempdir().unwrap();
    for (depth, shown) in [
        ("C:\\x", r#""C:\\x""#),
        ("a\"b", r#""a\"b""#),
        ("x\u{1}y", r#""x\u0001y""#),
    ] {
        let args = serde_json::json!({ "depth": depth }).to_string();
        let out = craft(
            home.path(),
            &["review", "start", "--engine-args", "-"],
            &args,
        );
        assert_eq!(out.status.code(), Some(2), "{depth:?}");
        let printed: Value = serde_json::from_slice(&out.stdout).unwrap();
        let why = printed
            .get("refused")
            .and_then(|r| r.get(0))
            .and_then(|r| r.get("why"))
            .and_then(Value::as_str)
            .unwrap();
        assert_eq!(
            why,
            format!("review: depth={shown} is not light or full. Nothing ran."),
            "{depth:?}"
        );
        let stderr = String::from_utf8(out.stderr).unwrap();
        assert_eq!(stderr, format!("craft: {why}\n"), "{depth:?}");
    }
}

/// A Windows-style path an error quotes keeps its backslashes as written.
#[test]
fn an_error_quoting_a_windows_path_prints_its_backslashes_as_is() {
    let home = tempfile::tempdir().unwrap();
    let h = home.path();
    let run = h.join("run");
    let path = r"C:\nope\repo";
    let argv = [
        "audit",
        "start",
        "--run-dir",
        run.to_str().unwrap(),
        "--cwd",
        path,
        "--no-gate",
        "--no-dimensions",
    ];
    let out = craft(h, &argv, "");
    let stderr = String::from_utf8(out.stderr).unwrap();
    assert_eq!(out.status.code(), Some(2), "{stderr}");
    assert!(
        stderr.starts_with(r"craft: reading the repository C:\nope\repo"),
        "{stderr:?}"
    );
    assert!(!stderr.contains("u005c"), "{stderr:?}");
}
