//! A scratch checkout the checks' tests write and run over.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

pub fn dir() -> TempDir {
    tempfile::tempdir().unwrap()
}

/// Writes `text` at `rel` under `root`, its directories made.
pub fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

/// Runs git in `root`, failing the test when it fails; its stdout, trimmed.
pub fn git(root: &Path, args: &[&str]) -> String {
    let ran = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        ran.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8(ran.stdout).unwrap().trim().to_owned()
}

/// Commits everything in `root`, initialising it first; the commit's id.
pub fn commit_all(root: &Path) -> String {
    if !root.join(".git").exists() {
        git(root, &["init", "-q"]);
    }
    git(root, &["add", "-A"]);
    git(
        root,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "base",
        ],
    );
    git(root, &["rev-parse", "HEAD"])
}

/// What a check said and returned.
pub struct Ran {
    pub code: u8,
    pub out: String,
    pub err: String,
}

/// Runs `check` over `root` with `args`.
pub fn run(check: crate::checks::Run, root: &Path, args: &[&str]) -> Ran {
    let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = check(root, &args, &mut out, &mut err).unwrap();
    Ran {
        code,
        out: String::from_utf8(out).unwrap(),
        err: String::from_utf8(err).unwrap(),
    }
}
