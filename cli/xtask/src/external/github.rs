//! What GitHub returns for a PR, read into the fields the matcher uses: the inline review comments
//! (`gh api repos/<repo>/pulls/<n>/comments --paginate --slurp`, flattened) and the PR's view
//! (`gh pr view <n> --json reviews,headRefName,commits,author,headRepository,headRepositoryOwner,isCrossRepository`).
//! A field that is absent or of another type reads as
//! absent, as a JavaScript reader's `undefined` would.

use craft_store::js::{Js, Obj};

#[derive(Debug, Clone, Default)]
pub struct Comment {
    /// The REST id; `None` when absent.
    pub id: Option<f64>,
    pub login: String,
    pub body: String,
    pub path: Option<String>,
    pub line: Option<f64>,
    pub original_commit_id: Option<String>,
    pub created_at: String,
    pub html_url: Option<String>,
    /// A reply's root; `None` (or 0) on a root comment.
    pub in_reply_to: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct Review {
    pub login: String,
    pub body: String,
    pub submitted_at: String,
    pub commit: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct PrView {
    pub author: Option<String>,
    pub head_ref: String,
    /// The head branch's repository, `owner/name` lower-cased; `None` when gh names none (a deleted fork).
    pub head_repo: Option<String>,
    /// `isCrossRepository`; `None` when absent.
    pub cross: Option<bool>,
    pub commits: Vec<String>,
    pub reviews: Vec<Review>,
}

pub fn text(o: &Obj, k: &str) -> Option<String> {
    o.get(k).and_then(Js::as_str).map(str::to_owned)
}

fn number(o: &Obj, k: &str) -> Option<f64> {
    o.get(k).and_then(Js::as_num)
}

/// `o[k].login`.
fn login(o: &Obj, k: &str) -> Option<String> {
    o.get(k).and_then(Js::as_obj).and_then(|u| text(u, "login"))
}

impl Comment {
    pub fn read(o: &Obj) -> Self {
        Self {
            id: number(o, "id"),
            login: login(o, "user").unwrap_or_default(),
            body: text(o, "body").unwrap_or_default(),
            path: text(o, "path"),
            // `line ?? original_line`: the line on the PR's head, else where it was written.
            line: number(o, "line").or_else(|| number(o, "original_line")),
            original_commit_id: text(o, "original_commit_id"),
            created_at: text(o, "created_at").unwrap_or_default(),
            html_url: text(o, "html_url"),
            in_reply_to: number(o, "in_reply_to_id").filter(|n| *n != 0.0 && !n.is_nan()),
        }
    }
}

impl PrView {
    pub fn read(o: &Obj) -> Self {
        let list = |k: &str| o.get(k).and_then(Js::as_arr).unwrap_or_default();
        Self {
            author: login(o, "author"),
            head_ref: text(o, "headRefName").unwrap_or_default(),
            head_repo: login(o, "headRepositoryOwner")
                .zip(
                    o.get("headRepository")
                        .and_then(Js::as_obj)
                        .and_then(|r| text(r, "name")),
                )
                .map(|(owner, name)| format!("{owner}/{name}").to_lowercase()),
            cross: match o.get("isCrossRepository") {
                Some(Js::Bool(b)) => Some(*b),
                _ => None,
            },
            commits: list("commits")
                .iter()
                .filter_map(Js::as_obj)
                .map(|c| text(c, "oid").unwrap_or_default())
                .collect(),
            reviews: list("reviews")
                .iter()
                .filter_map(Js::as_obj)
                .map(|r| Review {
                    login: login(r, "author").unwrap_or_default(),
                    body: text(r, "body").unwrap_or_default(),
                    submitted_at: text(r, "submittedAt").unwrap_or_default(),
                    commit: r
                        .get("commit")
                        .and_then(Js::as_obj)
                        .and_then(|c| text(c, "oid")),
                })
                .collect(),
        }
    }
}

impl PrView {
    /// Whether the head branch lives in `repo` (`owner/name`) itself — gh names that repository and no fork — so a
    /// run on a branch of that name in a checkout of `repo` is on it.
    pub fn head_in(&self, repo: &str) -> bool {
        self.cross != Some(true)
            && self
                .head_repo
                .as_deref()
                .is_some_and(|h| h.eq_ignore_ascii_case(repo))
    }
}

/// The comments of `--paginate --slurp`'s pages, one array: each page's comments in order.
pub fn flatten(pages: Js) -> Result<Js, &'static str> {
    const EXPECTED: &str = "expected an array of comment pages";
    let Js::Arr(pages) = pages else {
        return Err(EXPECTED);
    };
    let mut out = Vec::new();
    for page in pages {
        let Js::Arr(items) = page else {
            return Err(EXPECTED);
        };
        out.extend(items);
    }
    Ok(Js::Arr(out))
}

/// The comments a flattened answer holds.
pub fn comments(flat: &Js) -> Result<Vec<Comment>, &'static str> {
    flat.as_arr()
        .ok_or("expected an array of comments")?
        .iter()
        .map(|item| {
            item.as_obj()
                .map(Comment::read)
                .ok_or("expected a comment object")
        })
        .collect()
}
