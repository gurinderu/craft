//! The profile's `[allowed]` section (realm @nick/craft, node #844): `lenses`, each `profile:lens`
//! the reviewer confirmed, the whole composition of an ordinary review
//! ([`crate::composition::allow`]). A section apart from `[lenses]`, so a binary that knows only
//! that one neither misreads the list nor drops it on a write: it keeps a section it does not know.
//! Beside it, `[allowed_from]`: the craft version, the roster and the repository's own reviewers a
//! list was written from, so a review names each lens craft added since and each reviewer the
//! repository added since, which the list cuts (realm @nick/craft, nodes #899, #916) —
//! a section of its own, as a binary that knows `[allowed]` alone refuses a field it does not know
//! there, and a list it cannot read allows nothing. That binary keeps the section on its writes as
//! it was, whatever list it writes or removes, so the section holds the list it was written with
//! too, and stands for no list but that one: beside another list, or none, it is no stamp at all.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::section::SectionError;

/// The section's name in the profile.
pub(super) const SECTION: &str = "allowed";

/// The name of the section saying what the list was written from.
pub(super) const FROM: &str = "allowed_from";

/// The section as the profile holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllowedSection {
    pub lenses: Vec<String>,
}

/// What a list was written from: the craft that wrote it, every name a list could hold then
/// ([`crate::composition::allow::current::roster`]), and the repository's own reviewers then, each
/// `extra:<agent>` ([`crate::extra::present`]) — `None` in a record written before craft kept them
/// (realm @nick/craft, node #916).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AllowedFrom {
    pub craft: String,
    pub roster: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reviewers: Option<Vec<String>>,
}

/// `[allowed_from]` as the profile holds it: what the list was written from, and that list. A field
/// of its own for the reviewers, where a craft that does not know it reads the record as before:
/// none of these fields refuses one it does not know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Stamp {
    craft: String,
    roster: Vec<String>,
    list: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reviewers: Option<Vec<String>>,
}

/// What a write does with the section: keeps the one the profile holds, replaces it with a list
/// and what it was written from, or removes both.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Allowing {
    #[default]
    Keep,
    Set(Vec<String>, AllowedFrom),
    Remove,
}

/// The `[allowed]` list of the profile at `path`; `None` when the profile or the section is absent.
///
/// # Errors
/// When the profile cannot be read, is not TOML, or the section is not a list of names.
pub fn of(path: &Path) -> Result<Option<Vec<String>>, SectionError> {
    let section: Option<AllowedSection> = super::section::of(path, SECTION)?;
    Ok(section.map(|s| s.lenses))
}

/// What the profile at `path` says its list was written from; `None` when the profile, the list or
/// the section is absent (a list written before craft recorded it, or by hand), or the section was
/// written with another list than the one the profile holds — a craft that does not know it wrote
/// or removed the list since, keeping the section as it was.
///
/// # Errors
/// When the profile cannot be read, is not TOML, or either section is not of its shape.
pub fn from(path: &Path) -> Result<Option<AllowedFrom>, SectionError> {
    let Some(stamp) = super::section::of::<Stamp>(path, FROM)? else {
        return Ok(None);
    };
    let sorted = |mut l: Vec<String>| {
        l.sort_unstable();
        l
    };
    let held = of(path)?.map(sorted);
    Ok((held == Some(sorted(stamp.list))).then_some(AllowedFrom {
        craft: stamp.craft,
        roster: stamp.roster,
        reviewers: stamp.reviewers,
    }))
}

/// `table`, a profile about to be written, with the section as `allowing` says.
///
/// # Errors
/// When the list cannot be put in TOML.
pub(super) fn write(table: &mut toml::Table, allowing: &Allowing) -> Result<(), toml::ser::Error> {
    match allowing {
        Allowing::Keep => {}
        Allowing::Remove => {
            table.remove(SECTION);
            table.remove(FROM);
        }
        Allowing::Set(lenses, from) => {
            let section = AllowedSection {
                lenses: lenses.clone(),
            };
            table.insert(
                SECTION.to_owned(),
                toml::Value::Table(toml::Table::try_from(section)?),
            );
            let stamp = Stamp {
                craft: from.craft.clone(),
                roster: from.roster.clone(),
                list: lenses.clone(),
                reviewers: from.reviewers.clone(),
            };
            table.insert(
                FROM.to_owned(),
                toml::Value::Table(toml::Table::try_from(stamp)?),
            );
        }
    }
    Ok(())
}
