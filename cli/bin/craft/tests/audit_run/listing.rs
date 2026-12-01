#![expect(
    clippy::unwrap_used,
    reason = "fixture failures must fail the owning test"
)]
//! A whole-project `craft audit run` lists the tracked files once, the scout's listing; a run that
//! names a `--path` lists them once more, before its host is asked anything, to refuse a path that
//! holds no file.

use super::fixture::Bench;

/// How many times a run with `extra` asked git to list the tracked files.
fn listings(extra: &[&str]) -> usize {
    let b = Bench::new();
    let real = String::from_utf8(
        std::process::Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    std::fs::create_dir_all(b.path("bin")).unwrap();
    crate::common::write_executable(
        &b.path("bin/git"),
        &format!(
            "#!/bin/sh\necho \"$*\" >> \"$FIXTURE/git-calls\"\nexec {} \"$@\"\n",
            real.trim()
        ),
    )
    .unwrap();
    let path = format!(
        "{}:{}",
        b.path("bin").display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = b
        .command("codex", "ok")
        .env("PATH", path)
        .arg("--cwd")
        .arg(b.path("repo"))
        .arg("--run-dir")
        .arg(b.path("run"))
        .args(extra)
        .output()
        .unwrap();
    b.expect(&out, 0);
    std::fs::read_to_string(b.path("git-calls"))
        .unwrap()
        .lines()
        .filter(|l| l.contains("ls-files"))
        .count()
}

#[test]
fn a_whole_project_run_lists_its_files_once_and_a_path_run_checks_the_path_first() {
    assert_eq!(listings(&[]), 1);
    assert_eq!(listings(&["--path", "tool.py"]), 2);
}
