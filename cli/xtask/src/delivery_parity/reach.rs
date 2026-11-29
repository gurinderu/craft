//! Which of a group's requirement keys a body reaches: its phrases matched whole and case-sensitively in the body,
//! the frontmatter stripped first so a `description:` cannot stand in for a body that lost an outcome.

use super::tables::Group;
use crate::js;

/// The length of a `---` line opening `text`: `---\n` or `---\r\n`.
fn fence(text: &str) -> Option<usize> {
    let rest = text.strip_prefix("---")?;
    let eol = if rest.starts_with("\r\n") {
        2
    } else {
        usize::from(rest.starts_with('\n'))
    };
    (eol > 0).then_some(3 + eol)
}

/// Where the body begins after a frontmatter block opening `text` — `^(?:[^\S\r\n]*\r?\n)*---\r?\n[\s\S]*?\r?\n---\r?\n`,
/// blank lines before it allowed: an authoring slip there must not let the block be measured as body.
fn frontmatter_end(text: &str) -> Option<usize> {
    let mut at = 0;
    let open = loop {
        let rest = text.get(at..)?;
        if let Some(len) = fence(rest) {
            break at + len;
        }
        let blank = rest.trim_start_matches(|c| js::is_space(c) && c != '\r' && c != '\n');
        let blank = blank.strip_prefix('\r').unwrap_or(blank);
        at = text.len() - blank.strip_prefix('\n')?.len();
    };
    let body = text.get(open..)?;
    body.match_indices('\n').find_map(|(i, _)| {
        let close = body.get(i + 1..).and_then(fence)?;
        Some(open + i + 1 + close)
    })
}

/// `text` without a leading byte-order mark and a leading frontmatter block.
pub fn strip_frontmatter(text: &str) -> &str {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let end = frontmatter_end(text).unwrap_or(0);
    text.get(end..).unwrap_or(text)
}

/// A character that joins a word on either side of a phrase: `\w` (ASCII) or `-`, so `At-risk` is not found in
/// `At-risky` nor `Clean` in `Semi-Clean`.
fn joins(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Whether `phrase` stands in `text` as a whole word, anywhere.
pub fn reaches(text: &str, phrase: &str) -> bool {
    let mut from = 0;
    while let Some(at) = text.get(from..).and_then(|rest| rest.find(phrase)) {
        let start = from + at;
        let (before, after) = (text.get(..start), text.get(start + phrase.len()..));
        let before = before.and_then(|b| b.chars().next_back());
        if !joins(before) && !joins(after.and_then(|a| a.chars().next())) {
            return true;
        }
        let step = text
            .get(start..)
            .and_then(|r| r.chars().next())
            .map_or(1, char::len_utf8);
        from = start + step;
    }
    false
}

/// The keys of `group` the body reaches, in the group's order.
pub fn reported<'a>(body: &str, group: Group<'a>) -> Vec<&'a str> {
    let text = strip_frontmatter(body);
    group
        .iter()
        .filter(|(_, phrases)| phrases.iter().any(|p| reaches(text, p)))
        .map(|(key, _)| *key)
        .collect()
}
