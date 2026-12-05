//! The index lines the retro offer counts ([`super`]): this repository's review runs since its
//! last `retro` record, each with its verdict and the pull request it names — those of one craft
//! version, and apart those marked a release's review, of any version (realm @nick/craft, nodes
//! #658, #763).

use std::path::Path;

use craft_store::js::{Js, Obj};
use craft_store::read::{self, Skipped};

use super::{Row, Since};

/// The review runs of `version`, and the release reviews of any version, that the store at `store`
/// files under `key`, since its last retro.
pub(super) fn read(store: &Path, key: &str, version: &str) -> Since {
    let (mut runs, mut releases) = (Vec::new(), Vec::new());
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
            && !r.get("nested").is_some_and(Js::truthy)
        {
            let row = Row {
                ts,
                verdict: text(&r, "verdict"),
                pr: craft_store::record::pr_number(r.get("pr")),
                version: text(&r, "craftVersion"),
            };
            if r.get("release") == Some(&Js::Bool(true)) {
                releases.push(row.clone());
            }
            if r.text_units("craftVersion") == version {
                runs.push(row);
            }
        }
    }));
    for rows in [&mut runs, &mut releases] {
        rows.retain(|r| last_retro.as_ref().is_none_or(|l| r.ts > *l));
        rows.sort_by(|a, b| a.ts.cmp(&b.ts));
    }
    Since {
        runs,
        releases,
        last_retro,
    }
}
