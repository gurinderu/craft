//! The profile's `[allowed]` section (realm @nick/craft, node #844): `lenses`, each `profile:lens`
//! the reviewer confirmed, the whole composition of an ordinary review
//! ([`crate::composition::allow`]). A section apart from `[lenses]`, so a binary that knows only
//! that one neither misreads the list nor drops it on a write: it keeps a section it does not know.

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::section::SectionError;

/// The section's name in the profile.
pub(super) const SECTION: &str = "allowed";

/// The section as the profile holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AllowedSection {
    pub lenses: Vec<String>,
}

/// What a write does with the section: keeps the one the profile holds, replaces it, or removes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Allowing {
    #[default]
    Keep,
    Set(Vec<String>),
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

/// `table`, a profile about to be written, with the section as `allowing` says.
///
/// # Errors
/// When the list cannot be put in TOML.
pub(super) fn write(table: &mut toml::Table, allowing: &Allowing) -> Result<(), toml::ser::Error> {
    match allowing {
        Allowing::Keep => {}
        Allowing::Remove => {
            table.remove(SECTION);
        }
        Allowing::Set(lenses) => {
            let section = AllowedSection {
                lenses: lenses.clone(),
            };
            table.insert(
                SECTION.to_owned(),
                toml::Value::Table(toml::Table::try_from(section)?),
            );
        }
    }
    Ok(())
}
