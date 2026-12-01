//! The run store as the PR-reply check reads it: the index the record writer files into
//! (`integrations/shared/craft-log-run.mjs`), line by line with a malformed line passed over, and
//! the detail file of each run of the head. A detail file that cannot be read or parsed stops the
//! check, never reads as "no run": a false refusal stops a lawful reply (realm @nick/craft, #838).

use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::Path;

use crate::hook::counts::{clean, lenses_ran};
use crate::hook::record::{Detail, Line, detail_read};

/// Whether the store at `store` holds a finished craft:review run of `head`; an index not yet
/// written holds none. Why not, when the index, or the detail file of a run of `head` none other
/// outweighs, cannot be read.
pub fn read_head(store: &Path, head: &str) -> Result<bool, String> {
    let index = store.join("index.jsonl");
    let file = match File::open(&index) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("{}: {e}", index.display())),
    };
    let mut unread = None;
    for bytes in BufReader::new(file).split(b'\n') {
        let bytes = bytes.map_err(|e| format!("{}: {e}", index.display()))?;
        let Ok(line) = serde_json::from_slice::<Line>(&bytes) else {
            continue;
        };
        if line.head.as_deref() != Some(head) || !review(&line) {
            continue;
        }
        match detail_read(store, &line) {
            Ok(detail) if read(&line, detail.as_ref()) => return Ok(true),
            Ok(_) => {}
            Err(why) => unread = Some(why),
        }
    }
    unread.map_or(Ok(false), Err)
}

/// Whether `line` is a craft:review run its index line does not already rule out.
fn review(line: &Line) -> bool {
    matches!(line.name.as_deref(), Some("review" | "cli-review"))
        && line.kind.as_deref() == Some("workflow")
        && line.nested != Some(true)
        && line.dirty != Some(true)
        && clean(line.verdict.as_deref())
}

/// Whether `line`, with its detail file `detail`, is a finished craft:review run that read its
/// head: any depth and any scope, delta and light included, unlike the full review a PR's opening
/// asks for (realm @nick/craft, node #541) — but not nested, not on a dirty tree, not partial, not
/// INCOMPLETE or PARTIAL COVERAGE (a stopped run is INCOMPLETE), and with its lenses run.
fn read(line: &Line, detail: Option<&Detail>) -> bool {
    let Some(d) = detail else { return false };
    review(line)
        && d.partial != Some(true)
        && lenses_ran(line.verdict.as_deref(), d.lens_rounds.as_deref())
}

#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
