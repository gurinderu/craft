//! The pull request a reply goes to, as GitHub has it, asked with `gh` within a bound: its head,
//! author and reviews (`gh pr view --json url,headRefOid,author,reviews`, each review's `commit`),
//! then its review comments' `original_commit_id` (`gh api --paginate`), the commit each was
//! written on — a reply in a thread keeps its thread's. The author's own reviews are left out: each
//! reply the author writes in a thread files a review on the head of that moment (observed on
//! cli/cli#15100, gh 2.105.0), which would read as a review of the fixes.

use std::path::Path;
use std::process::{Command, Output};
use std::time::Duration;

use super::command::Target;
use super::judge::Pr;
use super::view::{read, route, sha};
use crate::hook::bounded;

/// Two calls within the hook's 30 s, beside git's.
const LIMIT: Duration = Duration::from_secs(10);
/// What gh says of a number or branch that is no pull request.
const NO_PR: [&str; 2] = [
    "Could not resolve to a PullRequest",
    "no pull requests found",
];

fn gh(dir: &Path, args: &[&str]) -> Result<Output, String> {
    let mut cmd = Command::new("gh");
    cmd.current_dir(dir).args(args);
    bounded::output(cmd, LIMIT)
}

fn first_line(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    text.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or_default()
        .to_owned()
}

/// The PR `target` names, asked from `dir`; `Ok(None)` when gh says there is none.
pub fn pr(dir: &Path, target: &Target) -> Result<Option<Pr>, String> {
    let mut args = vec!["pr", "view"];
    args.extend(target.selector.as_deref());
    if let Some(repo) = &target.repo {
        let repo = match &target.host {
            Some(host) => format!("{host}/{repo}"),
            None => repo.clone(),
        };
        return view(dir, &[args, vec!["-R", &repo]].concat());
    }
    view(dir, &args)
}

fn view(dir: &Path, args: &[&str]) -> Result<Option<Pr>, String> {
    let fields = ["--json", "url,headRefOid,author,reviews"];
    let out = gh(dir, &[args, &fields].concat())?;
    if !out.status.success() {
        let why = first_line(&out.stderr);
        if NO_PR.iter().any(|n| why.contains(n)) {
            return Ok(None);
        }
        return Err(format!("gh pr view failed ({}): {why}", out.status));
    }
    let (url, head, mut reviewed) = read(&out.stdout)?;
    reviewed.extend(comments(dir, &url)?);
    reviewed.retain(|c| sha(c));
    reviewed.sort();
    reviewed.dedup();
    Ok(Some(Pr {
        url,
        head,
        reviewed,
    }))
}

/// The commits the review comments of the PR at `url` were written on.
fn comments(dir: &Path, url: &str) -> Result<Vec<String>, String> {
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
    args.extend([route.as_str(), "--jq", ".[].original_commit_id"]);
    let out = gh(dir, &args)?;
    if !out.status.success() {
        let why = first_line(&out.stderr);
        return Err(format!(
            "gh api failed on the PR's review comments ({}): {why}",
            out.status
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim().to_owned())
        .collect())
}
