//! A review started on a pull request (`--pr`) files its number on the record's index line, and a
//! release-please PR's review files the release mark beside it, which the session start takes as
//! the retro's occasion "a release's full review just ran" (realm @nick/craft, nodes #763, #658).
//! The change is one of documentation alone, so the run finishes at its start; gh is a stand-in
//! answering `pr view` and HOME a temporary directory.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

mod common;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// Paths of one case: the repository, the run, HOME and a PATH whose `gh` answers `pr view` with
/// a pull request at the repository's `HEAD` whose head branch is `head_branch`.
struct Case {
    repo: PathBuf,
    run: PathBuf,
    home: PathBuf,
    path: String,
}

fn case(root: &Path, head_branch: &str, detach: bool) -> Case {
    let (repo, bin) = (root.join("repo"), root.join("bin"));
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("README.md"), "x\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "init"]);
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    // A change no lens reads: the run ends at its start.
    std::fs::write(repo.join("CHANGELOG.txt"), "## 1.0.0\n").unwrap();
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-qm", "chore: release 1.0.0"]);
    if detach {
        git(&repo, &["checkout", "-q", "--detach"]);
    }
    let head = git(&repo, &["rev-parse", "HEAD"]);
    let view = json!({"number": 41, "headRefName": head_branch, "headRefOid": head,
        "isCrossRepository": false});
    std::fs::create_dir_all(&bin).unwrap();
    let script = format!(
        "#!/bin/sh\ncase \"$1 $2\" in\n  \"pr view\") printf '%s' '{view}' ;;\n  *) echo \"unexpected: $*\" >&2; exit 2 ;;\nesac\n"
    );
    common::write_executable(&bin.join("gh"), &script).unwrap();
    let path = std::env::join_paths(
        std::iter::once(bin).chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap()
    .into_string()
    .unwrap();
    Case {
        repo,
        run: root.join("run"),
        home: root.join("home"),
        path,
    }
}

fn craft(c: &Case, args: &[&str], stdin: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_craft"))
        .args(args)
        .current_dir(&c.repo)
        .env("PATH", &c.path)
        .env("HOME", &c.home)
        .env_remove("CRAFT_ROOT")
        .env_remove("CLAUDE_PLUGIN_ROOT")
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CRAFT_RETRO_HOOK")
        .env_remove("CRAFT_ROLE_HOOK")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stdin.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// `craft review start` filing its record under this craft's version, with `--pr 41` when `pr`:
/// the index line it filed.
fn reviewed(c: &Case, pr: bool) -> Value {
    reviewed_as(c, pr, env!("CARGO_PKG_VERSION"))
}

/// [`reviewed`], the record filed under craft `version`.
fn reviewed_as(c: &Case, pr: bool, version: &str) -> Value {
    let (repo, run) = (c.repo.display().to_string(), c.run.display().to_string());
    let mut args = vec![
        "review",
        "start",
        "--no-recall",
        "--no-gate",
        "--record",
        version,
        "--cwd",
        &repo,
        "--run-dir",
        &run,
    ];
    if pr {
        args.extend(["--pr", "41"]);
    }
    let out = craft(c, &args, "");
    let step: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    assert_eq!(step.get("done"), Some(&json!(true)), "{out:?}");
    let index = c.home.join(".craft").join("runs").join("index.jsonl");
    let index = std::fs::read_to_string(index).unwrap();
    serde_json::from_str(index.lines().last().unwrap()).unwrap()
}

fn session_start(c: &Case) -> String {
    let input = json!({"cwd": c.repo, "session_id": "s1", "source": "startup"});
    let out = craft(c, &["hook", "session-start"], &input.to_string());
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn root() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    (tmp, root)
}

#[test]
fn a_release_please_prs_review_is_marked_and_offered_a_retro() {
    let (_tmp, root) = root();
    let c = case(&root, "release-please--branches--main", true);
    let line = reviewed(&c, true);
    assert_eq!(
        (&line["pr"], &line["release"]),
        (&json!(41), &json!(true)),
        "{line}"
    );
    assert_eq!(
        line["branch"],
        json!(""),
        "a detached tree names no branch: {line}"
    );
    let said = session_start(&c);
    assert!(
        said.contains("a release's review (PR #41, craft ") && said.contains("craft:retro"),
        "{said}"
    );
}

#[test]
fn an_ordinary_prs_review_names_the_pr_alone_and_is_offered_nothing() {
    let (_tmp, root) = root();
    let c = case(&root, "feat/docs", true);
    let line = reviewed(&c, true);
    assert_eq!(line["pr"], json!(41), "{line}");
    assert_eq!(line.get("release"), None, "{line}");
    assert_eq!(session_start(&c), "", "one ordinary run is no occasion");
}

#[test]
fn a_review_with_no_pr_names_neither() {
    let (_tmp, root) = root();
    let c = case(&root, "release-please--branches--main", false);
    let line = reviewed(&c, false);
    assert_eq!(
        (line.get("pr"), line.get("release")),
        (None, None),
        "{line}"
    );
}

/// The release is reviewed by the craft installed before it, so its record is filed under the
/// older version, and the session start that follows runs the release's own (realm @nick/craft,
/// node #763): the release's review is offered across versions until a retro is filed after it.
#[test]
fn a_release_review_filed_by_the_craft_before_it_is_offered_by_the_next() {
    let (_tmp, root) = root();
    let c = case(&root, "release-please--branches--main", true);
    let line = reviewed_as(&c, true, "0.0.1");
    assert_eq!(
        (&line["craftVersion"], &line["release"]),
        (&json!("0.0.1"), &json!(true))
    );
    let said = session_start(&c);
    assert!(
        said.contains("a release's review (PR #41, craft 0.0.1)")
            && said.contains("(`--version 0.0.1`)"),
        "{said}"
    );

    let done = craft(&c, &["runs", "retro-done"], "");
    assert!(done.status.success(), "{done:?}");
    std::fs::remove_file(c.home.join(".craft").join("retro-offered.json")).unwrap();
    assert_eq!(session_start(&c), "", "the retro filed after it covers it");
}
