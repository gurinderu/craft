//! `gh`'s answers about a pull request, read: `gh pr view --json url,headRefOid,author,reviews`
//! and the PR's URL as the route of its review comments.

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct View {
    url: String,
    head_ref_oid: String,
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

/// `gh pr view`'s answer: the PR's URL, its head, and the commits its reviews were made on, but
/// its author's.
pub fn read(stdout: &[u8]) -> Result<(String, String, Vec<String>), String> {
    let view: View = serde_json::from_slice(stdout)
        .map_err(|e| format!("gh pr view answered no PR this check reads ({e})"))?;
    if !sha(&view.head_ref_oid) {
        return Err(format!(
            "gh pr view answered a head {:?} this check cannot read",
            view.head_ref_oid
        ));
    }
    let author = login(view.author.as_ref());
    let reviewed = view
        .reviews
        .iter()
        .filter(|r| author.is_none() || login(r.author.as_ref()) != author)
        .filter_map(|r| r.commit.as_ref()?.oid.clone())
        .collect();
    Ok((view.url, view.head_ref_oid, reviewed))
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
