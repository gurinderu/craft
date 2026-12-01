//! `gh`'s answers about a pull request, read: `gh pr view --json` [`FIELDS`], the PR's URL as the
//! route of its review comments, and those comments' authors and commits.

use serde::Deserialize;

use super::judge::Pr;

/// The fields `gh pr view --json` is asked for.
pub const FIELDS: &str = "url,headRefOid,baseRefName,author,reviews";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    url: String,
    head_ref_oid: String,
    base_ref_name: Option<String>,
    author: Option<Login>,
    #[serde(default)]
    reviews: Vec<Review>,
}

#[derive(Deserialize)]
struct Login {
    login: Option<String>,
}

#[derive(Deserialize)]
struct Review {
    author: Option<Login>,
    commit: Option<Oid>,
}

#[derive(Deserialize)]
struct Oid {
    oid: Option<String>,
}

fn login(l: Option<&Login>) -> Option<&str> {
    l.and_then(|l| l.login.as_deref())
}

/// A full commit name gh answered, nothing else: it goes to git as an argument.
pub fn sha(s: &str) -> bool {
    s.len() == 40 && s.chars().all(|c| c.is_ascii_hexdigit())
}

/// `gh pr view`'s answer: the PR, the commits its reviews were made on but its author's, and its
/// author.
pub fn read(stdout: &[u8]) -> Result<(Pr, Option<String>), String> {
    let view: View = serde_json::from_slice(stdout)
        .map_err(|e| format!("gh pr view answered no PR this check reads ({e})"))?;
    if !sha(&view.head_ref_oid) {
        return Err(format!(
            "gh pr view answered a head {:?} this check cannot read",
            view.head_ref_oid
        ));
    }
    let author = login(view.author.as_ref()).map(str::to_owned);
    let reviewed = view
        .reviews
        .iter()
        .filter(|r| author.is_none() || login(r.author.as_ref()) != author.as_deref())
        .filter_map(|r| r.commit.as_ref()?.oid.clone())
        .collect();
    let base = view.base_ref_name.filter(|b| !b.is_empty());
    let pr = Pr {
        url: view.url,
        head: view.head_ref_oid,
        base,
        reviewed,
    };
    Ok((pr, author))
}

/// The commits of the review comments gh listed as `<login>\t<commit>` lines, but the ones
/// `author` wrote, as the reviews' are left out.
pub fn commented(stdout: &[u8], author: Option<&str>) -> Vec<String> {
    String::from_utf8_lossy(stdout)
        .lines()
        .filter_map(|l| {
            let (login, commit) = l.trim().rsplit_once('\t').unwrap_or(("", l.trim()));
            (author != Some(login)).then(|| commit.to_owned())
        })
        .collect()
}

/// `https://<host>/<owner>/<repo>/pull/<n>` as its host and `repos/<owner>/<repo>/pulls/<n>`.
pub fn route(url: &str) -> Option<(&str, String)> {
    let rest = url.strip_prefix("https://")?;
    let mut parts = rest.split('/');
    let (host, owner, repo) = (parts.next()?, parts.next()?, parts.next()?);
    let (pull, n) = (parts.next()?, parts.next()?);
    let named = |p: &str| !p.is_empty() && !p.starts_with('-');
    let number = !n.is_empty() && n.chars().all(|c| c.is_ascii_digit());
    (pull == "pull" && number && named(host) && named(owner) && named(repo))
        .then(|| (host, format!("repos/{owner}/{repo}/pulls/{n}")))
}

#[cfg(test)]
#[path = "view_tests.rs"]
mod tests;
