//! `craft engine-map <engine> workflow.js:<line>:<column>`: a position in a built engine, read back to where it was
//! written (realm @nick/craft, #210, #348). The Workflow tool reports a failure as `at workflow.js:<line>:<column>` —
//! a column of the bundled file, but a line counted with meta cut out, and not naming the engine — so the engine is
//! named apart: `workflow.js:<line>:<column>` is read in the harness's numbering, a bare `<line>:<column>` in the
//! file's own. It prints the integrations/claude-code/src/ or integrations/shared/ file, line and column with the
//! source line — for an engine that ships no map, the shipped file's own line and its text. Columns and the cut of a
//! long line count UTF-16 code units, as the harness and the map do.

use std::path::Path;

mod harness;
mod place;
mod vlq;

pub use place::{Place, locate};

pub const USAGE: &str = "usage: craft engine-map <engine> workflow.js:<line>:<column>   (as the Workflow tool reports it; a bare <line>:<column> is a line of workflows/<engine>.js itself)";

/// `<line>:<column>` and whether it was given as `workflow.js:…`; `None` when it is neither form.
#[must_use]
pub fn position(at: &str) -> Option<(bool, usize, usize)> {
    let (harness, rest) = at
        .strip_prefix("workflow.js:")
        .map_or((false, at), |r| (true, r));
    let (line, column) = rest.split_once(':')?;
    let number = |s: &str| {
        (!s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
            .then(|| s.parse().unwrap_or(usize::MAX))
    };
    Some((harness, number(line)?, number(column)?))
}

/// The lines to print for `engine` at `at` (`workflow.js:<line>:<column>` or `<line>:<column>`) under the plugin
/// `root`; `Err(None)` when `at` is neither form, `Err(Some(why))` when it reads back to nothing.
///
/// # Errors
/// When the position is malformed, or no source and no shipped line is there to read.
pub fn read(root: &Path, engine: &str, at: &str) -> Result<Vec<String>, Option<String>> {
    let (harness, line, column) = position(at).filter(|_| !engine.is_empty()).ok_or(None)?;
    place::report(root, engine, harness, line, column).map_err(Some)
}

#[cfg(test)]
mod tests;
