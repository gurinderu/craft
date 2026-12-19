//! The PROJECT MEMORY block of one lens prompt (realm @nick/craft, node #874): the records whose
//! changed files the lens's pathspec shows — a rule only when it names the lens or none —, the
//! closest to those files first (the file itself, then its directory, then broader; whole-repository
//! rules last; newer first within each), at most [`RECORDS_MAX`] in [`CHARS_MAX`], each fenced as
//! data and the ones cut named.

mod cut;

use std::cmp::Reverse;

use super::{Slot, SlotRecord, pathspec};
use crate::content::{self, ContentError, vars};
use crate::memory::scope_parts;
use crate::tool::lens_words;
use cut::cut_line;

/// The most records one lens is handed.
const RECORDS_MAX: usize = 8;
/// The most characters its records take, about 1.5k tokens.
const CHARS_MAX: usize = 6000;
/// How much of a record's title and ground a lens is shown.
const TITLE_MAX: usize = 200;
const REASON_MAX: usize = 600;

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

/// Whether a lens is shown `title` whole: a lens sets nothing aside on a record whose title it
/// saw cut, since the cut may lose the clause that narrows it (realm @nick/craft, node #987).
pub(in crate::memory) fn shows_title_whole(title: &str) -> bool {
    crate::plain::line(title).chars().count() <= TITLE_MAX
}

/// Whether a lens is shown `reason` whole: a lens sets nothing aside on a record whose ground it
/// saw cut, since the cut may lose a condition that narrows it (realm @nick/craft, node #987).
pub(in crate::memory) fn shows_reason_whole(reason: &str) -> bool {
    crate::plain::line(reason).chars().count() <= REASON_MAX
}

/// `s` plain on one line ([`crate::plain::line`], realm @nick/craft, node #858), at most `max`
/// characters.
fn line(s: &str, max: usize) -> String {
    crate::plain::line(s).chars().take(max).collect()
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

/// The records of `lens` over `spec` its block shows, each with its fenced text, and those it
/// withholds: the closest first, up to [`RECORDS_MAX`] in [`CHARS_MAX`].
fn chosen<'a>(
    slot: &'a Slot,
    spec: &str,
    lens: &str,
) -> (Vec<(&'a SlotRecord, String)>, Vec<&'a SlotRecord>) {
    let (mut kept, mut used, mut cut) = (Vec::new(), 0, Vec::new());
    for r in ordered(slot, spec, lens) {
        let text = fenced(r);
        let len = text.chars().count();
        if kept.len() < RECORDS_MAX && (kept.is_empty() || used + len <= CHARS_MAX) {
            used += len;
            kept.push((r, text));
        } else {
            cut.push(r);
        }
    }
    (kept, cut)
}

/// The ids of the records the block of `lens` over `spec` shows, the withheld ones not among
/// them: what a set-aside of that lens may cite (realm @nick/craft, node #874).
#[must_use]
pub fn lens_shown(slot: &Slot, spec: &str, lens: &str) -> Vec<String> {
    chosen(slot, spec, lens)
        .0
        .into_iter()
        .map(|(r, _)| r.id.clone())
        .collect()
}

/// The PROJECT MEMORY block of `lens` over `spec`; '' when no record is in its slice.
///
/// # Errors
/// When its content file is missing.
pub fn lens_block(slot: &Slot, spec: &str, lens: &str) -> Result<String, ContentError> {
    let (kept, cut) = chosen(slot, spec, lens);
    if kept.is_empty() {
        return Ok(String::new());
    }
    let texts: Vec<String> = kept.into_iter().map(|(_, t)| t).collect();
    let block = content::prompt(
        "lens-memory",
        &vars([("records", texts.join("\n")), ("cut", cut_line(&cut))]),
    )?;
    Ok(format!("\n{block}"))
}
