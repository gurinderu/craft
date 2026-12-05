//! The index lines the retro offer counts ([`super`]): this repository's review runs of one craft
//! version since its last `retro` record, each with its verdict, the release mark and the pull
//! request it names (realm @nick/craft, nodes #658, #763).

use std::path::Path;

use craft_store::js::{Js, Obj};
use craft_store::read::{self, Skipped};

use super::{Row, Since};

/// The pull request an index line names: a whole number above 0, exact as a double is.
fn pr_of(r: &Obj) -> Option<u64> {
    let n = r.get("pr").and_then(Js::as_num)?;
    let exact = n.fract() == 0.0 && n > 0.0 && n <= 9_007_199_254_740_991.0;
    exact.then(|| format!("{n}").parse().ok()).flatten()
}

/// The review runs of `version` that the store at `store` files under `key`, since its last retro.
pub(super) fn read(store: &Path, key: &str, version: &str) -> Since {
    let mut runs = Vec::new();
    let mut last_retro: Option<String> = None;
    let text = |r: &Obj, k: &str| r.text_units(k).to_utf8().unwrap_or_default();
    drop(read::index(store, &mut Skipped::default(), |_, r| {
        if r.text_units("project") != key {
            return;
        }
        let ts = text(&r, "ts");
        if r.text_units("kind") == craft_store::retro::DONE_KIND {
            last_retro = last_retro.take().max(Some(ts));
        } else if ["review", "cli-review"].contains(&text(&r, "name").as_str())
            && r.text_units("craftVersion") == version
            && !r.get("nested").is_some_and(Js::truthy)
        {
            let verdict = text(&r, "verdict");
            runs.push(Row {
                ts,
                verdict,
                release: r.get("release") == Some(&Js::Bool(true)),
                pr: pr_of(&r),
            });
        }
    }));
    runs.retain(|r| last_retro.as_ref().is_none_or(|l| r.ts > *l));
    runs.sort_by(|a, b| a.ts.cmp(&b.ts));
    Since { runs, last_retro }
}
