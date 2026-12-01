//! Which recorded projects are checkouts of a repository, by the GitHub repositories their git remotes name.

use std::collections::BTreeSet;

use craft_store::js::Obj;
use regex::Regex;

use super::str_of;

/// The GitHub `owner/name`s a `git remote -v` output names, lower-cased: https, ssh and scp-style URLs whose host is
/// github.com — the URL's host, not the name anywhere in it.
pub fn remote_repos(remote_v: &str) -> BTreeSet<String> {
    let repo = r"/?([A-Za-z0-9_.-]+)/([A-Za-z0-9_.-]+?)(?:\.git)?/?$";
    let host = r"(?:[^@/\s]+@)?(?i:github\.com)";
    let Ok(re) = Regex::new(&format!(
        r"^(?:(?:https|ssh)://{host}(?::[0-9]+)?/|{host}:){repo}"
    )) else {
        return BTreeSet::new();
    };
    remote_v
        .lines()
        .filter_map(|l| l.split_whitespace().nth(1))
        .filter_map(|url| re.captures(url))
        .filter_map(|m| {
            Some(format!("{}/{}", m.get(1)?.as_str(), m.get(2)?.as_str()).to_lowercase())
        })
        .collect()
}

/// The record projects that are checkouts of `repo` (`owner/name`), by what each project's git remotes name, in the
/// order the records name them; and, as `<dir>: <why>`, those whose remotes could not be read — a stale checkout
/// among them — skipped.
pub fn projects_of(
    records: &[Obj],
    repo: &str,
    remotes_of: &dyn Fn(&str) -> Result<String, String>,
) -> (Vec<String>, Vec<String>) {
    let mut dirs: Vec<String> = Vec::new();
    for d in records
        .iter()
        .map(|r| str_of(r, "project"))
        .filter(|d| !d.is_empty())
    {
        if !dirs.contains(&d) {
            dirs.push(d);
        }
    }
    let repo = repo.to_lowercase();
    let (mut found, mut skipped) = (Vec::new(), Vec::new());
    for d in dirs {
        match remotes_of(&d) {
            Ok(v) if remote_repos(&v).contains(&repo) => found.push(d),
            Ok(_) => {}
            Err(why) => skipped.push(format!("{d}: {why}")),
        }
    }
    (found, skipped)
}
