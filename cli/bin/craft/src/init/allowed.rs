//! The allowed lenses `craft init` shows and writes as the reviewer confirmed them (realm
//! @nick/craft, node #844): the whole composition of an ordinary review, so `--propose` prints
//! every lens of every profile for the reviewer to confirm a full list from.

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use craft_review::composition::allow;
use craft_review::profile::Profile;
use craft_review::project::allowed::{self, Allowing};
use serde_json::{Map, Value, json};

/// What a write does with the list: `--allow` replaces it, `--no-allow` removes it, neither keeps
/// it; a name a review would not know, or named twice, refuses the write.
pub fn confirmed(names: &[String], remove: bool) -> Result<Allowing> {
    if remove {
        return Ok(Allowing::Remove);
    }
    if names.is_empty() {
        return Ok(Allowing::Keep);
    }
    let profiles = Profile::all().context("reading the language profiles")?;
    allow::check(names, &profiles).map_err(|e| anyhow!("--allow: {e}"))?;
    Ok(Allowing::Set(names.to_vec()))
}

/// What `--propose` says of the list: the one the profile holds, in the `--allow` form a write
/// takes back (`null` with none), or why it could not be read; and every lens of each profile, the
/// floor's too, a full list to confirm.
pub fn proposed(profile: &Path) -> Result<Value> {
    let (held, unread) = match allowed::of(profile) {
        Ok(list) => (list, None),
        Err(e) => (None, Some(e.to_string())),
    };
    let profiles = Profile::all().context("reading the language profiles")?;
    let roster: Map<String, Value> = profiles
        .iter()
        .map(|p| {
            let lenses: Vec<String> = p
                .lenses
                .iter()
                .chain(&p.floor_lenses)
                .map(|l| format!("{}:{}", p.id, l.id))
                .collect();
            (p.id.clone(), json!(lenses))
        })
        .collect();
    Ok(json!({"held": held, "heldUnread": unread, "roster": roster}))
}
