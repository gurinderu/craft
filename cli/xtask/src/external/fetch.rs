//! What the command reads: the run store's records, the decisions file, and each PR from `gh` — through a cache
//! directory when one is named, whose files hold `gh`'s answers as compact JSON.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use craft_store::js::{Js, Obj};
use craft_store::read::{self, Skipped};

use super::Deps;
use super::github::{self, Comment, PrView};
use super::matching::BUCKETS;

mod cache;

use cache::load;
pub use cache::publish;

/// The store's records and the ones that did not read; why when the store is not there or cannot be listed — a
/// degraded read must not read as an empty store.
pub fn records(dir: &Path) -> Result<(Vec<Obj>, Skipped), String> {
    let mut skipped = Skipped::default();
    let mut out = Vec::new();
    match read::records(dir, &mut skipped, |_, o| out.push(o)) {
        Ok(()) => Ok((out, skipped)),
        Err(e) if e.kind() == ErrorKind::NotFound => {
            Err(format!("no run store at {}", dir.display()))
        }
        Err(e) => Err(format!("{}: {e}", dir.display())),
    }
}

/// The decisions file: an object of `<pr>:<id>` entries, each an object whose bucket override, when not null, is one
/// of [`BUCKETS`] and whose matches, when not null, are an array of objects.
pub fn decisions(file: &str) -> Result<Obj, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let Js::Obj(d) = craft_store::js::parse(&text).map_err(|e| format!("{file}: {e}"))? else {
        return Err(format!("{file}: not an object of \"<pr>:<id>\" decisions"));
    };
    for (k, e) in d.iter() {
        decision(e).map_err(|why| format!("{file}: {}: {why}", k.to_utf8_lossy()))?;
    }
    Ok(d)
}

/// What is wrong with one decision entry, if anything.
fn decision(e: &Js) -> Result<(), String> {
    let Js::Obj(e) = e else {
        return Err("not a decision".to_owned());
    };
    if let Some(b) = e.get("bucket").filter(|b| !matches!(b, Js::Null))
        && !b.as_str().is_some_and(|b| BUCKETS.contains(&b))
    {
        return Err(format!(
            "bucket {} is not one of {}",
            b.compact(),
            BUCKETS.join(", ")
        ));
    }
    let Some(m) = e.get("matches").filter(|m| !matches!(m, Js::Null)) else {
        return Ok(());
    };
    let m = m.as_arr().ok_or("matches is not an array")?;
    match m.iter().position(|x| x.as_obj().is_none()) {
        Some(i) => Err(format!("matches[{i}] is not an object")),
        None => Ok(()),
    }
}

/// One PR's comments and view.
pub fn pr(
    deps: &Deps<'_>,
    repo: &str,
    n: u64,
    cache: Option<&str>,
    notes: &mut Vec<String>,
) -> Result<(Vec<Comment>, PrView), String> {
    let file = |kind: &str| {
        cache.map(|c| Path::new(c).join(format!("{}-{n}.{kind}.json", repo.replacen('/', "_", 1))))
    };
    let api = [
        "api".to_owned(),
        format!("repos/{repo}/pulls/{n}/comments"),
        "--paginate".into(),
        "--slurp".into(),
    ];
    // --paginate --slurp: one array of pages, each page an array of comments.
    let comments = load(
        file("comments").as_deref(),
        "gh api",
        || github::flatten((deps.gh)(&api)?).map_err(|e| format!("gh api: {e}")),
        github::comments,
        |_| Ok(()),
        notes,
    )?;
    let view = [
        "pr".to_owned(),
        "view".into(),
        n.to_string(),
        "--repo".into(),
        repo.to_owned(),
        "--json".into(),
        "reviews,headRefName,commits,author,headRepository,headRepositoryOwner,isCrossRepository"
            .into(),
    ];
    let pr = load(
        file("pr").as_deref(),
        "gh pr view",
        || (deps.gh)(&view),
        |v| v.as_obj().map(PrView::read).ok_or("expected a PR object"),
        // An entry cached before the head repository was asked for would turn branch matching off unseen.
        |v| match v.as_obj().map(|o| o.get("isCrossRepository")) {
            Some(Some(_)) | None => Ok(()),
            Some(None) => Err("no head repository: cached before it was asked for"),
        },
        notes,
    )?;
    Ok((comments, pr))
}
