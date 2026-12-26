//! A prior finding's rationale and what it carries beyond it, as `integrations/shared/review-adjudicate.mjs` keeps
//! them: the marker a round appends (`baseWhy`), and the sites of later findings absorbed into the
//! prior (`absorbInto`, `splitAbsorbed`, `withoutAbsorbed`, `absorbedPromptBlock`). Absorbed is not
//! discarded: the site rides the prior's `why` into the ledger and is handed to its next
//! adjudicator, outside the capped rationale.

use craft_store::js::JsStr;
use serde_json::Value;

use crate::prompts::sanitize;

/// The markers a re-review appends to a prior's rationale, the latest one replacing the last.
const SUFFIXES: [&str; 5] = [INCOMPLETE, REGRESSED, CANNOT_TELL, NOT_RUN, RESOLVED];

/// The markers of a prior judged still broken, before what breaks it.
const INCOMPLETE: &str = " — fix incomplete";
const REGRESSED: &str = " — REGRESSED after fix";
/// The markers of a prior no judge had its word on: its adjudicator answered that it could not
/// tell, or gave no valid answer.
const CANNOT_TELL: &str = " — UNVERIFIED (adjudicator could not tell)";
const NOT_RUN: &str = " — still-open (adjudicator did not run";
/// What opens the parenthesis after such a marker when the judge lowered the severity, and what
/// takes its place once the lowering was taken back unverified ([`unverify_lowering`]). Both are part
/// of the marker and go with it when a judgement writes another ([`base_why`]); one that leaves the
/// rationale as it stands takes the unverified one off ([`once_judged`]).
const LOWERED: &str = " (severity lowered from ";
const LOWERING_UNVERIFIED: &str = " (severity lowering UNVERIFIED: ";

/// The mark before the adjudicator's note on a prior it judged resolved (realm @nick/craft, node
/// #982).
pub(crate) const RESOLVED: &str = " — resolved: ";

/// `why` without the adjudicator's note on a round that judged its prior resolved: a later round
/// that keeps the prior open, or resolves it with no note of its own, never carries that note as
/// its own (realm @nick/craft, node #982).
#[must_use]
pub(crate) fn without_resolved(why: &str) -> &str {
    why.rfind(RESOLVED)
        .and_then(|at| why.get(..at))
        .unwrap_or(why)
}

/// The opening of the mark a round puts after a prior's rationale when it reopens it.
pub(crate) const REOPENED: &str = " (reopened: ";
/// The opening of the mark a prior carries once the project rule that covered it no longer does.
pub(crate) const RULE_LET_GO: &str = " (its project rule's cover no longer holds: ";
/// The mark a prior carries once a record answering its question releases its deferral.
pub(crate) const DEFERRAL_RELEASED: &str = " (its deferral was released by a record that answers its question; not adjudicated this round, kept still open)";

/// The mark that opens an absorbed site's clause.
const MARK: &str = " — also reported at ";
/// How many absorbed sites a prior names before the rest become a count, as `ABSORBED_MAX`.
const ABSORBED_MAX: usize = 3;
/// The caps of an absorbed site's path and title, as `ABSORB_FILE_MAX` and `ABSORB_TITLE_MAX`.
const FILE_MAX: usize = 120;
const TITLE_MAX: usize = 160;
const MORE_HEAD: &str = " — (+";
const MORE_TAIL: &str = " more report(s) at this site)";

/// The rationale without the marker an earlier round appended, as `baseWhy`: a trailing
/// ` (reopened: …)`, then the latest round marker.
#[must_use]
pub fn base_why(why: &str) -> &str {
    let reopened = why.rfind(REOPENED).filter(|at| {
        why.get(*at..)
            .is_some_and(|t| t.js_trim_end().ends_with(')') && t.matches(')').count() == 1)
    });
    let why = reopened.and_then(|at| why.get(..at)).unwrap_or(why);
    let cut = SUFFIXES.iter().filter_map(|m| why.rfind(m)).max();
    cut.and_then(|at| why.get(..at)).unwrap_or(why)
}

/// The marker the latest round appended to `why`, with all that follows it; empty when there is none.
fn marked(why: &str) -> &str {
    why.get(base_why(why).len()..).unwrap_or("")
}

/// `why` before and after the parenthesis `open` starts right after its round marker; `None` when
/// the marker carries no such one.
fn around<'a>(why: &'a str, open: &str) -> Option<(&'a str, &'a str)> {
    let tail = marked(why);
    let said = [INCOMPLETE, REGRESSED]
        .iter()
        .find_map(|m| tail.strip_prefix(m)?.strip_prefix(open))?;
    let (_, after) = said.split_once(')')?;
    Some((why.get(..why.len() - said.len() - open.len())?, after))
}

/// `why` once its judge lowered the severity from `old` to `new` and named nothing that breaks it:
/// what an earlier round found still broken stays after its marker, any parenthesis of an earlier
/// lowering replaced. A rationale with no such marker is marked as a fix left incomplete.
pub(crate) fn lower(why: &str, old: &str, new: &str) -> String {
    let unlowered = [LOWERED, LOWERING_UNVERIFIED]
        .iter()
        .find_map(|open| around(why, open))
        .map_or_else(|| why.to_owned(), |(head, rest)| format!("{head}{rest}"));
    let base = base_why(&unlowered);
    let tail = unlowered.get(base.len()..).unwrap_or("");
    let (marker, rest) = [INCOMPLETE, REGRESSED]
        .iter()
        .find_map(|m| Some((*m, tail.strip_prefix(m)?)))
        .unwrap_or((INCOMPLETE, ""));
    format!("{base}{marker}{LOWERED}{old} to {new}){rest}")
}

/// `why` once the lowering of its severity its judge gave is taken back, no red team having
/// verified it for `cause`: the marker and what is still broken stay, and the mark in the
/// lowering's place leaves the prior [`unsettled`]. A rationale naming no lowering is marked as a
/// fix left incomplete.
pub(crate) fn unverify_lowering(why: &str, cause: &str) -> String {
    match around(why, LOWERED) {
        Some((head, rest)) => format!("{head}{LOWERING_UNVERIFIED}{cause}){rest}"),
        None => format!("{}{INCOMPLETE}{LOWERING_UNVERIFIED}{cause})", base_why(why)),
    }
}

/// `why` without what an earlier round's marker says of a judgement that was missing ([`unjudged`]),
/// for a judge that has now answered on the code and left the rationale as it stands.
pub(crate) fn once_judged(why: &str) -> String {
    let tail = marked(why);
    if tail.starts_with(CANNOT_TELL) || tail.starts_with(NOT_RUN) {
        return base_why(why).to_owned();
    }
    around(why, LOWERING_UNVERIFIED)
        .map_or_else(|| why.to_owned(), |(head, rest)| format!("{head}{rest}"))
}

/// What the latest round of `why` found still broken, as its marker carries it, any parenthesis of
/// a lowering left out; empty when it found nothing or said nothing of it.
pub(crate) fn still_broken(why: &str) -> &str {
    let tail = marked(why);
    let lowered = [LOWERED, LOWERING_UNVERIFIED]
        .iter()
        .find_map(|open| Some(around(why, open)?.1));
    lowered
        .or_else(|| {
            [INCOMPLETE, REGRESSED]
                .iter()
                .find_map(|m| tail.strip_prefix(m))
        })
        .and_then(|rest| rest.strip_prefix(": "))
        .unwrap_or("")
}

/// `text` sanitized and capped at `max` characters, as `clampField`.
fn clamp(text: &str, max: usize) -> String {
    let s = sanitize(text);
    if s.chars().count() > max {
        format!("{}…", s.chars().take(max).collect::<String>())
    } else {
        s
    }
}

/// An absorbed finding's site as its clause names it, as `absorbedSite`.
fn site(f: &Value) -> String {
    let text = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("");
    let file = Some(clamp(text("file"), FILE_MAX)).filter(|s| !s.is_empty());
    let title = Some(clamp(text("title"), TITLE_MAX)).filter(|s| !s.is_empty());
    format!(
        "{}:{}: {}",
        file.as_deref().unwrap_or("?"),
        f.get("line").and_then(Value::as_i64).unwrap_or(0),
        title.as_deref().unwrap_or("untitled")
    )
}

/// The overflow count `text` carries and the text without it.
fn overflow(text: &str) -> (usize, String) {
    let Some(at) = text.find(MORE_HEAD) else {
        return (0, text.to_owned());
    };
    let rest = text.get(at + MORE_HEAD.len()..).unwrap_or("");
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let tail = rest.get(digits..).unwrap_or("");
    match (
        rest.get(..digits).map(str::parse::<usize>),
        tail.strip_prefix(MORE_TAIL),
    ) {
        (Some(Ok(n)), Some(after)) => (n, format!("{}{after}", text.get(..at).unwrap_or(""))),
        _ => (0, text.to_owned()),
    }
}

/// `base` with `f`'s site added once, the fourth and later ones as a count, as `noteAbsorbed`.
fn note(base: &str, f: &Value) -> String {
    let clause = format!("{MARK}{}", site(f));
    if base.contains(&clause) {
        return base.to_owned();
    }
    if base.matches(MARK).count() < ABSORBED_MAX {
        return format!("{base}{clause}");
    }
    let (n, rest) = overflow(base);
    format!("{rest}{MORE_HEAD}{}{MORE_TAIL}", n + 1)
}

/// The prior's rationale `why` with `f` recorded on it, ahead of the round's marker, as
/// `absorbInto`.
#[must_use]
pub fn absorb_into(why: &str, f: &Value) -> String {
    let base = base_why(why);
    format!("{}{}", note(base, f), why.get(base.len()..).unwrap_or(""))
}

/// The rationale before any absorption, the named sites and the overflow count, as
/// `splitAbsorbed`.
fn split(why: &str) -> (String, Vec<String>, usize) {
    let (more, head) = overflow(base_why(why));
    let mut parts = head.split(MARK);
    let base = parts.next().unwrap_or("").to_owned();
    let sites = parts
        .map(|s| s.js_trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect();
    (base, sites, more)
}

/// The named sites `why` absorbed, and how many more it only counts.
pub(crate) fn sites(why: &str) -> (Vec<String>, usize) {
    let (_, sites, more) = split(why);
    (sites, more)
}

/// Whether `why` carries, in its round marker, the mark of a lowering no red team verified. An attack
/// that only quotes the mark does not count.
fn lowering_unverified(why: &str) -> bool {
    around(why, LOWERING_UNVERIFIED).is_some()
}

/// Which judgement the latest round of `why` was left without, by its marker alone: text that only
/// quotes one does not count. `None` when that round's judgement stands, or when it left the
/// finding open for another reason ([`unsettled`]).
pub(crate) fn unjudged(why: &str) -> Option<&'static str> {
    let tail = marked(why);
    if tail.starts_with(NOT_RUN) {
        Some("its adjudicator gave no valid answer")
    } else if tail.starts_with(CANNOT_TELL) {
        Some("its adjudicator could not tell")
    } else {
        lowering_unverified(why)
            .then_some("no red team verified the lower severity its adjudicator gave")
    }
}

/// Whether `why` carries the mark of a round that left its prior open with no judge's word on the
/// code: the judge did not run or could not tell, no red team verified the lower severity it gave,
/// or the round reopened it after the judges ran.
pub(crate) fn unsettled(why: &str) -> bool {
    [
        CANNOT_TELL,
        NOT_RUN,
        REOPENED,
        RULE_LET_GO,
        DEFERRAL_RELEASED,
    ]
    .iter()
    .any(|m| why.contains(m))
        || lowering_unverified(why)
}

/// The rationale as a prompt gets it, the absorbed sites lifted off, as `withoutAbsorbed`.
#[must_use]
pub fn without_absorbed(why: &str) -> String {
    let (base, _, _) = split(why);
    format!("{base}{}", why.get(base_why(why).len()..).unwrap_or(""))
}

/// The prompt lines that hand the absorbed sites to an adjudicator, empty when there are none, as
/// `absorbedPromptBlock`.
#[must_use]
pub fn prompt_block(why: &str) -> String {
    let (_, sites, more) = split(why);
    if sites.is_empty() && more == 0 {
        return String::new();
    }
    let mut lines: Vec<String> = sites.iter().map(|s| format!("  - {s}")).collect();
    if more > 0 {
        lines.push(format!(
            "  - (+{more} further report(s) at this site, not named individually)"
        ));
    }
    format!(
        "\nALSO REPORTED AT THIS SITE (further defects later rounds raised at the same file+rule; they are tracked ONLY through this finding and leave the ledger when it does):\n{}\nThey are part of what you are adjudicating: \"resolved\" requires that every one of them is gone too. If any of them still stands, return \"still-open\" and cite it in `attack`.\n",
        lines.join("\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(line: i64) -> Value {
        json!({"file": "a.rs", "line": line, "title": format!("t{line}")})
    }

    #[test]
    fn a_site_lands_ahead_of_the_marker_once_and_the_fourth_becomes_a_count() {
        let why = absorb_into("base — fix incomplete: x", &at(1));
        assert_eq!(
            why,
            "base — also reported at a.rs:1: t1 — fix incomplete: x"
        );
        assert_eq!(absorb_into(&why, &at(1)), why, "the same site once");
        let full = [2, 3, 4, 5]
            .iter()
            .fold(why, |w, l| absorb_into(&w, &at(*l)));
        assert_eq!(
            full,
            "base — also reported at a.rs:1: t1 — also reported at a.rs:2: t2 — also reported at a.rs:3: t3 — (+2 more report(s) at this site) — fix incomplete: x"
        );
        assert_eq!(without_absorbed(&full), "base — fix incomplete: x");
        let block = prompt_block(&full);
        assert!(
            block.contains("  - a.rs:3: t3\n  - (+2 further report(s)"),
            "{block}"
        );
        assert_eq!(prompt_block("plain"), "");
    }

    #[test]
    fn an_unverified_lowering_takes_the_place_of_the_lowering_it_names_and_nothing_else() {
        let why =
            "base — REGRESSED after fix (severity lowered from High to Low): empty (null) input";
        let marked = unverify_lowering(why, "c");
        assert_eq!(
            marked,
            "base — REGRESSED after fix (severity lowering UNVERIFIED: c): empty (null) input"
        );
        assert!(unsettled(&marked) && !unsettled(why));
        let absorbed = absorb_into(&marked, &at(1));
        assert_eq!(
            absorbed,
            "base — also reported at a.rs:1: t1 — REGRESSED after fix (severity lowering UNVERIFIED: c): empty (null) input"
        );
        assert_eq!(base_why(&absorbed), "base — also reported at a.rs:1: t1");
        assert_eq!(
            once_judged(&marked),
            "base — REGRESSED after fix: empty (null) input"
        );
        assert_eq!(once_judged(why), why);
        let bare = "base — fix incomplete (severity lowering UNVERIFIED: c)";
        assert_eq!(unverify_lowering("base", "c"), bare);
        assert_eq!(unverify_lowering(bare, "c"), bare, "one mark");
        let quoted = "base — fix incomplete: it said (severity lowering UNVERIFIED: c)";
        assert!(!unsettled(quoted), "an attack quoting the mark was judged");
    }

    /// Only the marker the last round appended says whether a judge had its word, whatever the
    /// rationale before it quotes; once a judge has answered, nothing of such a marker is left.
    #[test]
    fn a_round_with_no_judges_word_is_read_from_its_marker_and_gone_once_judged() {
        let quote = "it says — UNVERIFIED (adjudicator could not tell): n";
        let no_answer = "its adjudicator gave no valid answer";
        let no_red_team = "no red team verified the lower severity its adjudicator gave";
        for (why, cause, judged) in [
            ("w", None, "w"),
            ("w — fix incomplete: x", None, "w — fix incomplete: x"),
            (
                "w — still-open (adjudicator did not run; kept still-open by default)",
                Some(no_answer),
                "w",
            ),
            (
                "w — UNVERIFIED (adjudicator could not tell): n",
                Some("its adjudicator could not tell"),
                "w",
            ),
            (
                "w — REGRESSED after fix (severity lowering UNVERIFIED: c): x",
                Some(no_red_team),
                "w — REGRESSED after fix: x",
            ),
            ("w (reopened: r)", None, "w (reopened: r)"),
        ] {
            assert_eq!(unjudged(why), cause, "{why}");
            assert_eq!(once_judged(why), judged, "{why}");
        }
        let quoted = format!("{quote} — fix incomplete: x");
        assert_eq!(unjudged(&quoted), None);
        assert_eq!(once_judged(&quoted), quoted);
    }

    #[test]
    fn what_an_earlier_round_found_still_broken_is_read_past_its_marker() {
        for (why, broken) in [
            ("w", ""),
            ("w: x", ""),
            ("w — fix incomplete", ""),
            ("w — fix incomplete: a (b) c", "a (b) c"),
            ("w — REGRESSED after fix: a", "a"),
            (
                "w — fix incomplete (severity lowered from High to Low): a (b)",
                "a (b)",
            ),
            (
                "w — REGRESSED after fix (severity lowering UNVERIFIED: c): a",
                "a",
            ),
            ("w — fix incomplete (severity lowering UNVERIFIED: c)", ""),
            ("w — UNVERIFIED (adjudicator could not tell): n", ""),
        ] {
            assert_eq!(still_broken(why), broken, "{why}");
        }
    }
}
