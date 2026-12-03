//! A language's refinement of a general lens: a profile that extends another and names a lens of its
//! base's id keeps the base's brief and adds its own, for its own files only (realm @nick/craft,
//! node #845); the merge writes it ([`super::inherit`]), the lens prompts carry it after the brief.

use serde::Deserialize;

use super::Lens;
use crate::content::{self, ContentError, vars};

/// One profile's refinement of a lens it shares with its base.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Refinement {
    /// The language of the profile that refines, as its prompts name it (`Rust`).
    pub lang: String,
    /// The files it applies to: the diff globs that profile's lenses read, its own or inherited,
    /// unquoted, or what it detects.
    pub files: Vec<String>,
    /// Its brief, `content/prompts/<brief>.md`.
    pub brief: String,
}

impl Lens {
    /// What the lens is told to judge: its brief, then each refinement, said to hold for its files
    /// only.
    ///
    /// # Errors
    /// When a brief or the refinement template is missing.
    pub fn brief_text(&self) -> Result<String, ContentError> {
        let mut text = content::text(&self.brief)?;
        for r in &self.refinements {
            let files = r
                .files
                .iter()
                .map(|f| format!("`{f}`"))
                .collect::<Vec<_>>()
                .join(", ");
            let line = content::prompt(
                "lens-refinement",
                &vars([
                    ("lang", r.lang.clone()),
                    ("files", files),
                    ("brief", content::text(&r.brief)?),
                ]),
            )?;
            text.push('\n');
            text.push_str(line.trim_end());
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests;
