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

/// The decisions file: an object of `<pr>:<id>` entries, each bucket override one of [`BUCKETS`].
pub fn decisions(file: &str) -> Result<Obj, String> {
    let text = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let Js::Obj(d) = craft_store::js::parse(&text).map_err(|e| format!("{file}: {e}"))? else {
        return Err(format!("{file}: not an object of \"<pr>:<id>\" decisions"));
    };
    for (k, e) in d.iter() {
        let k = k.to_utf8_lossy();
        let Js::Obj(e) = e else {
            if matches!(e, Js::Null) {
                return Err(format!("{file}: {k}: not a decision"));
            }
            continue;
        };
        if let Some(b) = e.get("bucket").filter(|b| b.truthy())
            && !b.as_str().is_some_and(|b| BUCKETS.contains(&b))
        {
            let b = b.to_js_text().to_utf8_lossy();
            return Err(format!(
                "{file}: {k}: bucket {b} is not one of {}",
                BUCKETS.join(", ")
            ));
        }
        if e.get("matches")
            .is_some_and(|m| m.truthy() && m.as_arr().is_none())
        {
            return Err(format!("{file}: {k}: matches is not an array"));
        }
    }
    Ok(d)
}

/// One answer, from the cache when it holds it, else from `fetch` and kept there.
fn load<T>(
    file: Option<&Path>,
    source: &str,
    fetch: impl FnOnce() -> Result<Js, String>,
    decode: impl FnOnce(&Js) -> Result<T, &'static str>,
) -> Result<T, String> {
    if let Some(f) = file
        && f.exists()
    {
        let text = fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        let value = craft_store::js::parse(&text).map_err(|e| format!("{}: {e}", f.display()))?;
        return decode(&value).map_err(|e| format!("{}: {e}", f.display()));
    }
    let got = fetch()?;
    let decoded = decode(&got).map_err(|e| format!("{source}: {e}"))?;
    if let Some(f) = file {
        if let Some(dir) = f.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        fs::write(f, got.compact()).map_err(|e| format!("{}: {e}", f.display()))?;
    }
    Ok(decoded)
}

/// One PR's comments and view.
pub fn pr(
    deps: &Deps<'_>,
    repo: &str,
    n: u64,
    cache: Option<&str>,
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
        || {
            let pages = (deps.gh)(&api)?;
            Ok(github::flatten(
                pages
                    .as_arr()
                    .ok_or("gh api: expected an array of comment pages")?,
            ))
        },
        github::comments,
    )?;
    let view = [
        "pr".to_owned(),
        "view".into(),
        n.to_string(),
        "--repo".into(),
        repo.to_owned(),
        "--json".into(),
        "reviews,headRefName,commits,author".into(),
    ];
    let pr = load(
        file("pr").as_deref(),
        "gh pr view",
        || (deps.gh)(&view),
        |v| v.as_obj().map(PrView::read).ok_or("expected a PR object"),
    )?;
    Ok((comments, pr))
}
