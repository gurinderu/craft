//! The model's own HTML excerpts: in its code block, or in its words before
//! its answer (realm `@nick/craft`, node #1012).

use super::{markup, next_line, space};
use crate::pi::answer::{OPENER, opener_body};

fn ticks(line: &str) -> usize {
    let line = line.trim_start_matches(' ');
    line.len() - line.trim_start_matches('`').len()
}

/// A markdown code block open in the text read so far.
#[derive(Default)]
pub(super) struct Fence(Option<usize>);

impl Fence {
    /// Read a whole line: whether it opens, continues or closes a block.
    pub(super) fn read(&mut self, line: &str) -> bool {
        let ticks = ticks(line);
        match self.0 {
            Some(open) => {
                let bare = line.trim_matches(space).bytes().all(|b| b == b'`');
                if ticks >= open && bare {
                    self.0 = None;
                }
                true
            }
            None if ticks >= 3 => {
                self.0 = Some(ticks);
                true
            }
            None => false,
        }
    }
}

/// Words, not JSON events, are kept just before a page.
pub(super) fn words(kept: &str) -> bool {
    kept.split(['\r', '\n'])
        .map(|line| line.trim_matches(space))
        .any(|line| !line.is_empty() && !line.starts_with('{'))
}

// The first answer opener on a line of its own before `limit`, and where its
// block ends.
fn answer(page: &str, limit: usize) -> Option<(usize, usize)> {
    let mut openers = page.split_at(limit).0.match_indices(OPENER);
    let (start, mut rest) = openers.find_map(|(at, _)| Some((at, opener_body(page, at)?)))?;
    let mut fence = Fence(Some(3));
    while !rest.is_empty() && fence.0.is_some() {
        let (line, next) = next_line(rest);
        fence.read(line);
        rest = next;
    }
    Some((start, page.len() - rest.len()))
}

/// The text after a page that opens `page`. One after the model's words
/// that is not closed around an answer block ends where that block begins.
pub(super) fn page_end(page: &str, words: bool) -> &str {
    let whole = markup::after(page);
    // Only what the page would cover: the scan reads on past it.
    let covered = whole.map_or(page.len(), |rest| page.len() - rest.len());
    let Some((start, end)) = words.then(|| answer(page, covered)).flatten() else {
        return whole.unwrap_or_default();
    };
    match whole {
        Some(rest) if end <= covered => rest,
        _ => page.split_at(start).1,
    }
}
