//! The pull request a reply goes to, as GitHub has it, asked with `gh` within the check's
//! deadline: its head, base branch, author and reviews (`gh pr view --json`, each review's
//! `commit`), then its review comments' authors and `original_commit_id` (`gh api --paginate`),
//! the commit each was written on — a reply in a thread keeps its thread's. The author's own
//! reviews and review comments are left out: each reply the author writes in a thread files a
//! review on the head of that moment (observed on cli/cli#15100, gh 2.105.0), and a comment the
//! author writes on the head would read as a review of the fixes just the same.

use std::ffi::OsStr;
use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

use super::command::Target;
use super::deadline::Deadline;
use super::judge::Pr;
use super::view::{FIELDS, commented, read, route, sha};
use crate::hook::bounded;

/// One call's own bound, within the check's deadline.
const LIMIT: Duration = Duration::from_secs(10);
/// What gh says of a number or branch that is no pull request.
const NO_PR: [&str; 2] = [
    "Could not resolve to a PullRequest",
    "no pull requests found",
];
/// Each review comment as `<login>\t<commit>`.
const COMMENTS: &str = ".[] | [.user.login, .original_commit_id] | @tsv";

/// The `gh` program, and the deadline its calls keep.
pub struct Gh<'a> {
    pub program: &'a OsStr,
    pub deadline: &'a Deadline,
}

fn first_line(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .to_owned()
}

impl Gh<'_> {
    fn run(&self, dir: &Path, args: &[&str]) -> Result<Output, String> {
        let mut cmd = Command::new(self.program);
        cmd.current_dir(dir).args(args);
        bounded::output(cmd, self.deadline.bound(LIMIT)?)
    }

    /// The PR `target` names, asked from `dir`; `Ok(None)` when gh says there is none. The
    /// selector goes after `--`, so one that starts with `-` is no flag of gh's.
    pub fn pr(&self, dir: &Path, target: &Target) -> Result<Option<Pr>, String> {
        let repo = target.repo.as_ref().map(|repo| match &target.host {
            Some(host) => format!("{host}/{repo}"),
            None => repo.clone(),
        });
        let mut args = vec!["pr", "view", "--json", FIELDS];
        if let Some(repo) = &repo {
            args.extend(["-R", repo]);
        }
        if let Some(selector) = &target.selector {
            args.extend(["--", selector]);
        }
        let out = self.run(dir, &args)?;
        if !out.status.success() {
            let why = first_line(&out.stderr);
            if NO_PR.iter().any(|n| why.contains(n)) {
                return Ok(None);
            }
            return Err(format!("gh pr view failed ({}): {why}", out.status));
        }
        let (mut pr, author) = read(&out.stdout)?;
        pr.reviewed
            .extend(self.comments(dir, &pr.url, author.as_deref())?);
        pr.reviewed.retain(|c| sha(c));
        pr.reviewed.sort();
        pr.reviewed.dedup();
        Ok(Some(pr))
    }

    /// The commits the review comments of the PR at `url` were written on, but `author`'s.
    fn comments(&self, dir: &Path, url: &str, author: Option<&str>) -> Result<Vec<String>, String> {
        let Some((host, route)) = route(url) else {
            return Err(format!(
                "gh pr view answered a URL {url:?} this check cannot read"
            ));
        };
        let mut args = vec!["api", "--paginate"];
        if host != "github.com" {
            args.extend(["--hostname", host]);
        }
        let route = format!("{route}/comments?per_page=100");
        args.extend([route.as_str(), "--jq", COMMENTS]);
        let out = self.run(dir, &args)?;
        if !out.status.success() {
            let why = first_line(&out.stderr);
            return Err(format!(
                "gh api failed on the PR's review comments ({}): {why}",
                out.status
            ));
        }
        Ok(commented(&out.stdout, author))
    }
}

#[cfg(test)]
#[path = "github_tests.rs"]
mod tests;
