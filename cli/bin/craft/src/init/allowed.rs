//! The allowed lenses `craft init` shows and writes as the reviewer confirmed them (realm
//! @nick/craft, node #844): the whole composition of an ordinary review, so `--propose` prints
//! every lens of every profile for the reviewer to confirm a full list from, and the composition
//! the repository runs today, which `--allow-current` writes whole (node #899). Every list is
//! written with what it was written from, so a review names each lens craft adds later.

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use craft_review::composition::allow::{self, current};
use craft_review::extra::Present;
use craft_review::profile::Profile;
use craft_review::project::allowed::{self, AllowedFrom, Allowing};
use serde_json::{Map, Value, json};

/// What a write does with the list: `--allow` replaces it, `--allow-current` replaces it with the
/// composition the repository at `cwd` runs today, `--no-allow` removes it, none of them keeps it;
/// a name a review would not know, or named twice, refuses the write.
pub fn confirmed(names: &[String], (today, remove): (bool, bool), cwd: &Path) -> Result<Allowing> {
    if remove {
        return Ok(Allowing::Remove);
    }
    if names.is_empty() && !today {
        return Ok(Allowing::Keep);
    }
    let profiles = Profile::all().context("reading the language profiles")?;
    let names = if today {
        composition(cwd, &profiles)?
    } else {
        names.to_vec()
    };
    // An empty list allows no lens at all: never written for a repository whose files no
    // profile takes yet.
    if today && names.is_empty() {
        return Err(anyhow!(
            "--allow-current: no tracked file of this repository is taken by a profile, so the list would allow nothing — nothing written"
        ));
    }
    allow::check(&names, &profiles).map_err(|e| anyhow!("--allow: {e}"))?;
    Ok(Allowing::Set(names, stamp(&profiles, cwd)))
}

/// What a list written now is written from: this craft, every name a list may hold, and the
/// reviewers discovery picks in the repository at `cwd` (realm @nick/craft, node #916), so a review
/// names one added since and never one the list leaves out on purpose.
fn stamp(profiles: &[Profile], cwd: &Path) -> AllowedFrom {
    AllowedFrom {
        craft: env!("CARGO_PKG_VERSION").to_owned(),
        roster: current::roster(profiles),
        reviewers: Some(current::reviewer_entries(&reviewers(cwd).agents)),
    }
}

/// The reviewers discovery picks in the repository at `cwd` today, and the agent files it could not
/// read ([`craft_review::extra::present`]).
fn reviewers(cwd: &Path) -> Present {
    craft_review::extra::present(cwd, cwd).unwrap_or_default()
}

/// The composition the repository at `cwd` runs today ([`current::of_repo`]).
fn composition(cwd: &Path, profiles: &[Profile]) -> Result<Vec<String>> {
    let top = craft_review::git::toplevel(cwd)?;
    current::of_repo(&top, profiles).context("listing the repository's tracked files")
}

/// The list a write left in the profile and what it was written from, each `null` with none or
/// when it could not be read, and why the list could not be (`null` when it could): a write naming
/// no list keeps the one held as it is, readable or not, so it does not fail over it.
pub fn written(profile: &Path) -> (Value, Value, Value) {
    let from = allowed::from(profile).ok().flatten();
    match allowed::of(profile) {
        Ok(list) => (json!(list), json!(from), Value::Null),
        Err(e) => (Value::Null, json!(from), json!(e.to_string())),
    }
}

/// What `--propose` says of the list: the one the profile holds, in the `--allow` form a write
/// takes back (`null` with none), or why it could not be read; every lens of each profile, the
/// floor's too, a full list to confirm; the composition the repository at `cwd` runs today, which
/// `--allow-current` writes, and those of it `[lenses]` turns off; and, of a held list, what it was
/// written from, the lenses craft added since and the reviewers the repository added since, which
/// it cuts, and the agent files that could not be read.
pub fn proposed(cwd: &Path, profile: &Path) -> Result<Value> {
    let (held, unread) = match allowed::of(profile) {
        Ok(list) => (list, None),
        Err(e) => (None, Some(e.to_string())),
    };
    let profiles = Profile::all().context("reading the language profiles")?;
    let roster: Map<String, Value> = profiles
        .iter()
        .map(|p| (p.id.clone(), json!(current::names_of(p))))
        .collect();
    let (today, today_unread) = match composition(cwd, &profiles) {
        Ok(c) => (Some(c), None),
        Err(e) => (None, Some(format!("{e:#}"))),
    };
    let off: Vec<String> = craft_review::project::lenses::of(profile)
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, s)| *s == craft_review::composition::State::Off)
        .map(|(l, _)| l)
        .filter(|l| today.as_ref().is_some_and(|t| t.contains(l)))
        .collect();
    let mut out = json!({
        "held": held,
        "heldUnread": unread,
        "roster": roster,
        "current": today,
        "currentUnread": today_unread,
        "currentOff": off,
    });
    if let (Some(list), Some(o)) = (&held, out.as_object_mut()) {
        o.extend(since(profile, list, today.as_deref(), &reviewers(cwd)));
    }
    Ok(out)
}

/// Of a held `list`: what it was written from (`writtenFrom`, `null` when the profile does not say,
/// `writtenFromUnread` when it could not be read); the names of `today` craft added since and the
/// reviewers of `present` the repository added since, which the list cuts (`newSince`, `null` when
/// it cannot be told: no roster, or no composition read) — each reviewer it does not name when the
/// record does not say which the repository had (realm @nick/craft, node #916); and the agent files
/// that could not be read, a reviewer among them neither named nor offered (`newSinceUnread`).
fn since(
    profile: &Path,
    list: &[String],
    today: Option<&[String]>,
    present: &Present,
) -> Map<String, Value> {
    let (from, unread) = match allowed::from(profile) {
        Ok(f) => (f, None),
        Err(e) => (None, Some(e.to_string())),
    };
    // The repository's own reviewers are no lens craft adds: they are new against its own record.
    let reviewer = format!("{}:", allow::EXTRA);
    let new = from.as_ref().zip(today).map(|(f, today)| {
        let lenses = current::new_since(today, &f.roster, list)
            .into_iter()
            .filter(|l| !l.starts_with(&reviewer));
        let had = f.reviewers.as_deref().unwrap_or_default();
        let theirs = current::new_since(&current::reviewer_entries(&present.agents), had, list);
        lenses.chain(theirs).collect::<Vec<_>>()
    });
    [
        ("writtenFrom", json!(from.map(|f| f.craft))),
        ("writtenFromUnread", json!(unread)),
        ("newSince", json!(new)),
        ("newSinceUnread", json!(present.unread)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}
