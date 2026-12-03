//! The PROJECT MEMORY block of one lens prompt (realm @nick/craft, node #874): the records whose
//! changed files the lens's pathspec shows — a rule only when it names the lens or none —, the
//! closest to those files first (the file itself, then its directory, then broader; whole-repository
//! rules last; newer first within each), at most [`RECORDS_MAX`] in [`CHARS_MAX`], each fenced as
//! data and the ones cut named.

use std::cmp::Reverse;

use super::{Slot, SlotRecord, pathspec};
use crate::content::{self, ContentError, vars};
use crate::memory::scope_parts;
use crate::tool::lens_words;

/// The most records one lens is handed.
const RECORDS_MAX: usize = 8;
/// The most characters its records take, about 1.5k tokens.
const CHARS_MAX: usize = 6000;
/// How much of a record's title and ground a lens is shown.
const TITLE_MAX: usize = 200;
const REASON_MAX: usize = 600;
/// How many of the cut records' ids are named.
const CUT_NAMED: usize = 20;

/// How far `r`'s scope is from the closest of the changed files the lens is shown: 0 for the file
/// itself, 1 its directory, more for broader; a whole-repository rule after every other.
fn distance(r: &SlotRecord, shown: &[&String]) -> usize {
    if r.whole_rule() {
        return usize::MAX;
    }
    let scope = scope_parts(&r.scope).len();
    shown
        .iter()
        .map(|f| scope_parts(f).len().saturating_sub(scope))
        .min()
        .unwrap_or(usize::MAX)
}

/// The records `lens` over `spec` is handed, in the order it reads them.
pub(super) fn ordered<'a>(slot: &'a Slot, spec: &str, lens: &str) -> Vec<&'a SlotRecord> {
    let mut out: Vec<(usize, &SlotRecord)> = slot
        .records
        .iter()
        .filter(|r| {
            let own = lens_words(&r.lens);
            own.is_empty() || own.iter().any(|l| l == &lens.to_lowercase())
        })
        .filter_map(|r| {
            let shown: Vec<&String> = r
                .files
                .iter()
                .filter(|f| pathspec::shows(spec, f))
                .collect();
            (!shown.is_empty()).then(|| (distance(r, &shown), r))
        })
        .collect();
    out.sort_by_key(|(d, r)| (*d, Reverse(r.when.as_str())));
    out.into_iter().map(|(_, r)| r).collect()
}

/// `s` on one line, at most `max` characters.
fn line(s: &str, max: usize) -> String {
    let one: Vec<&str> = s
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    one.join(" ").chars().take(max).collect()
}

/// One record, fenced: every field on a line of its own, so nothing it says starts a line.
fn fenced(r: &SlotRecord) -> String {
    let links = if r.link.is_empty() {
        "none".to_owned()
    } else {
        line(&r.link, TITLE_MAX)
    };
    let lens = if r.lens.is_empty() {
        String::new()
    } else {
        format!("\n  lens: {}", line(&r.lens, TITLE_MAX))
    };
    format!(
        "BEGIN RECORD {id} ({kind})\n  scope: `{scope}`{lens}\n  claim: {title} — {reason}\n  Links: {links}\n  {history}\nEND RECORD {id}",
        id = r.id,
        kind = r.kind.name(),
        scope = line(&r.scope, TITLE_MAX),
        title = line(&r.title, TITLE_MAX),
        reason = line(&r.reason, REASON_MAX),
        history = line(&r.history.line, REASON_MAX),
    )
}

/// The line naming the records cut; '' when none was.
fn cut_line(cut: &[&SlotRecord]) -> String {
    if cut.is_empty() {
        return String::new();
    }
    let mut ids: Vec<&str> = cut.iter().take(CUT_NAMED).map(|r| r.id.as_str()).collect();
    if cut.len() > CUT_NAMED {
        ids.push("…");
    }
    format!(
        "\n{} more record(s) in your slice withheld to keep this prompt small, farther from your files: {}",
        cut.len(),
        ids.join(", ")
    )
}

/// The PROJECT MEMORY block of `lens` over `spec`; '' when no record is in its slice.
///
/// # Errors
/// When its content file is missing.
pub fn lens_block(slot: &Slot, spec: &str, lens: &str) -> Result<String, ContentError> {
    let all = ordered(slot, spec, lens);
    if all.is_empty() {
        return Ok(String::new());
    }
    let (mut kept, mut used) = (Vec::new(), 0);
    let mut cut = Vec::new();
    for r in all {
        let text = fenced(r);
        let len = text.chars().count();
        if kept.len() < RECORDS_MAX && (kept.is_empty() || used + len <= CHARS_MAX) {
            used += len;
            kept.push(text);
        } else {
            cut.push(r);
        }
    }
    let block = content::prompt(
        "lens-memory",
        &vars([("records", kept.join("\n")), ("cut", cut_line(&cut))]),
    )?;
    Ok(format!("\n{block}"))
}
