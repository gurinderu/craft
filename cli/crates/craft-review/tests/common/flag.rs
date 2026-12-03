//! A trunk where pull request #5 merged a flag that ships off, and a review of it driven to its end
//! with the `errors` lens setting the flag finding aside on the record it is handed (realm
//! @nick/craft, node #874).
#![expect(
    clippy::unwrap_used,
    reason = "the helpers of these tests fail loudly, like the tests they serve"
)]

use std::path::Path;
use std::process::Command;

pub mod run;

/// git in `dir`, author and committer dated `date`; its stdout.
fn git(dir: &Path, date: &str, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .env("GIT_AUTHOR_DATE", date)
        .env("GIT_COMMITTER_DATE", date)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_owned()
}

/// A trunk where pull request #5 added `src/lib.rs` with its flag off, merged on 2026-05-02 and
/// in no release tag, `HEAD` on the merge; the commit before it returned, the base of the review.
pub fn merged_flag() -> (tempfile::TempDir, String) {
    let t = tempfile::tempdir().unwrap();
    let d = t.path();
    let day = "2026-05-01T08:00:00+0000";
    git(d, day, &["init", "-q", "-b", "main"]);
    git(
        d,
        day,
        &[
            "remote",
            "add",
            "origin",
            "https://github.com/Owner/Repo.git",
        ],
    );
    std::fs::write(d.join("README.md"), "x\n").unwrap();
    git(d, day, &["add", "."]);
    git(d, day, &["commit", "-qm", "init"]);
    let base = git(d, day, &["rev-parse", "HEAD"]);
    let opened = "2026-05-02T10:00:00+0000";
    git(d, opened, &["checkout", "-qb", "feat5"]);
    std::fs::create_dir_all(d.join("src")).unwrap();
    std::fs::write(d.join("src/lib.rs"), "pub const FLAG: bool = false;\n").unwrap();
    git(d, opened, &["add", "."]);
    git(d, opened, &["commit", "-qm", "feat: the flag, off"]);
    let merged = "2026-05-02T12:00:00+0000";
    git(d, merged, &["checkout", "-q", "main"]);
    let subject = "Merge pull request #5 from owner/feat5";
    git(
        d,
        merged,
        &["merge", "-q", "--no-ff", "-m", subject, "feat5"],
    );
    git(
        d,
        merged,
        &["update-ref", "refs/remotes/origin/main", "HEAD"],
    );
    let head = [
        "symbolic-ref",
        "refs/remotes/origin/HEAD",
        "refs/remotes/origin/main",
    ];
    git(d, merged, &head);
    (t, base)
}

pub const CLAIM: &str = "the flag ships off until the follow-up turns it on in the next release";
