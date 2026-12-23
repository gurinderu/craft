//! `craft engine-map <engine> workflow.js:<line>:<column>`: a position in a built engine, read back to where it was
//! written (realm @nick/craft, #210, #348). The Workflow tool reports a failure as `at workflow.js:<line>:<column>` —
//! a column of the bundled file, but a line counted with meta cut out, and not naming the engine — so the engine is
//! named apart: `workflow.js:<line>:<column>` is read in the harness's numbering, a bare `<line>:<column>` in the
//! file's own. It prints the integrations/claude-code/src/ or integrations/shared/ file, line and column with the
//! source line — for an engine that ships no map, the shipped file's own line and its text. Columns and the cut of a
//! long line count UTF-16 code units, as the harness and the map do.

use std::io;
use std::path::{Path, PathBuf};

mod harness;
mod place;
pub mod vlq;

pub use place::{Place, locate};

pub const USAGE: &str = "usage: craft engine-map <engine> workflow.js:<line>:<column>   (as the Workflow tool reports it; a bare <line>:<column> is a line of workflows/<engine>.js itself)";

/// A bad invocation, or a valid position whose source could not be read.
#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error("{USAGE}")]
    Usage,
    #[error(transparent)]
    Lookup(#[from] LookupError),
}

/// What prevented a position from resolving to a source or shipped line.
#[derive(Debug, thiserror::Error)]
pub enum LookupError {
    #[error("{path}: {source}", path = path.display())]
    ReadFile { path: PathBuf, source: io::Error },
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error(
        "'{0}' is not an engine name — a name, not a path, names a file under the plugin's workflows"
    )]
    BadEngine(String),
    #[error(
        "{file}.map is absent — {file} is not bundled (or no such engine): read the position in that file itself"
    )]
    MissingMap { file: String, source: io::Error },
    #[error("{file}: {source}")]
    Json {
        file: String,
        source: serde_json::Error,
    },
    #[error("not a Base64 VLQ digit: '{0}'")]
    InvalidDigit(char),
    #[error("a VLQ number runs past the end of segment '{0}'")]
    IncompleteSegment(String),
    #[error("source map segment '{segment}' has {fields} fields — a segment has 1, 4 or 5")]
    SegmentArity { segment: String, fields: usize },
    #[error("a Base64 VLQ field exceeds 64 bits")]
    VlqOverflow,
    #[error("source map coordinate is out of range")]
    CoordinateOverflow,
    #[error(
        "{file}:{line}:{column} maps to no source — the banner (meta, the version stamp) and the closing call of __run are not mapped"
    )]
    NoSource {
        file: String,
        line: usize,
        column: usize,
    },
    #[error("line {line} is past the end of {file} ({count} lines)")]
    PastEnd {
        line: usize,
        file: String,
        count: usize,
    },
    #[error(
        "workflow.js:{0} is the wrapper line that stands in for meta — the harness's own line, not the engine's"
    )]
    WrapperLine(usize),
    #[error(
        "{file} is absent beside its map — a workflow.js:<line> counts that file's lines with meta cut out, so it cannot be read without it: give the file's own <line>:<column>"
    )]
    MissingBundle { file: String },
    #[error("workflow.js:{0}: file line is out of range")]
    LineOverflow(usize),
}

/// `<line>:<column>` and whether it was given as `workflow.js:…`; `None` when it is neither form.
#[must_use]
pub fn position(at: &str) -> Option<(bool, usize, usize)> {
    let (harness, rest) = at
        .strip_prefix("workflow.js:")
        .map_or((false, at), |r| (true, r));
    let (line, column) = rest.split_once(':')?;
    let number = |s: &str| {
        s.bytes().all(|b| b.is_ascii_digit()).then_some(())?;
        s.parse().ok()
    };
    Some((harness, number(line)?, number(column)?))
}

/// The lines to print for `engine` at `at` (`workflow.js:<line>:<column>` or `<line>:<column>`) under the plugin
/// `root`.
///
/// # Errors
/// [`ReadError::Usage`] for an empty engine or malformed position, [`ReadError::Lookup`] when it cannot be resolved.
pub fn read(root: &Path, engine: &str, at: &str) -> Result<Vec<String>, ReadError> {
    let (harness, line, column) = position(at)
        .filter(|_| !engine.is_empty())
        .ok_or(ReadError::Usage)?;
    Ok(place::report(root, engine, harness, line, column)?)
}

#[cfg(test)]
mod tests;
