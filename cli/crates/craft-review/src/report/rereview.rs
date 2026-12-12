//! What a report says about the round it was in its branch's chain: which round, what it built on,
//! what its lenses reviewed, and what became of each finding the prior round left.

use crate::prompts::ReScope;
use crate::rereview::{Fate, PriorFinding};
use crate::state::RunState;

/// One line on the round: its number and what it built on and reviewed.
pub(crate) fn rereview_line(state: &RunState) -> String {
    let line = round_line(state);
    match &state.chain.branch_from {
        Some(from) => format!("{line}; {from}"),
        None => line,
    }
}

/// The round's number and what it built on and reviewed.
fn round_line(state: &RunState) -> String {
    let c = &state.chain;
    let Some(prior) = &c.prior else {
        let why = c.unchained.as_deref().unwrap_or("no chain was read");
        return format!("round {}, a first review ({why})", c.round.max(1));
    };
    let head = prior.head.get(..12).unwrap_or(&prior.head);
    let scope = match (&state.context.re_review, &c.rescan) {
        (ReScope::Fixes, _) => format!("its lenses reviewed only the fix commits since `{head}`"),
        (_, Some(why)) => format!("its lenses reviewed the whole diff again: {why}"),
        (_, None) => "its lenses reviewed the whole diff again".into(),
    };
    format!(
        "round {} of this branch, building on round {} at `{head}` (run {}); {scope}",
        c.round, prior.round, prior.dir
    )
}

fn label(fate: Fate) -> &'static str {
    match fate {
        Fate::Resolved => "Resolved",
        Fate::Pending | Fate::StillOpen => "Still open",
        Fate::Regressed => "Regressed",
        Fate::Carried => "Carried (set aside by its author; its carry-check gave no answer)",
        Fate::Retired => "Retired (set aside by its author, the code around it unchanged)",
        Fate::Unverified => "Carried unverified (never checked against the code)",
        Fate::Deferred => "Known and deferred (its question still holds)",
        Fate::SetAside => "Set aside by a remembered record (listed under its own section below)",
        Fate::Covered => "Covered by a project rule last round (its rule not yet read again)",
        Fate::Reverify => {
            "Reopened, never verified (its record set it aside before any verifier judged it): verified anew as this round's finding"
        }
    }
}

fn entry(p: &PriorFinding) -> String {
    let r = &p.row;
    let mut e = format!(
        "- {}: **{}** `{}:{}` — {}\n",
        label(p.fate),
        r.severity,
        super::shown(&r.file),
        r.line,
        super::one_line(&r.title)
    );
    if p.fate != Fate::Resolved {
        e.push_str(&format!("  - Why: {}\n", super::one_line(&r.why)));
    }
    e
}

/// The report's re-review section: the round, and each prior finding with its fate; the still
/// open and regressed ones hold the verdict by their severity, as a new confirmed finding would.
pub(crate) fn section(state: &RunState) -> String {
    let c = &state.chain;
    let mut out = format!("## Re-review\n\nThis is {}.\n", rereview_line(state));
    if c.prior.is_none() {
        out.push('\n');
        return out;
    }
    let [resolved, open, regressed, carried, unverified, retired] = c.tally();
    out.push_str(&format!(
        "\nThe prior round's findings: {resolved} resolved, {open} still open, {regressed} regressed, {carried} carried, {unverified} carried unverified, {retired} retired; {} tombstone(s) of resolved or retired findings carried. Still-open and regressed ones count toward the verdict by their severity.\n\n",
        c.tombstones.len()
    ));
    for p in &c.priors {
        out.push_str(&entry(p));
    }
    if !c.priors.is_empty() {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::LedgerRow;

    /// A prior round's finding is listed plain: what its lens wrote reaches no terminal as an
    /// escape (realm @nick/craft, node #858), its file spelled as a new entry's is (node #884).
    #[test]
    fn a_prior_finding_is_listed_plain() {
        let esc = |t: &str| format!("\u{1b}]0;pwned\u{7}{t}\u{1b}[2J");
        let p = PriorFinding {
            row: LedgerRow {
                file: esc("src/lib.rs"),
                line: 3,
                severity: "Medium".into(),
                title: esc("a\nbug"),
                why: esc("it breaks"),
                ..LedgerRow::default()
            },
            fate: Fate::StillOpen,
            located: false,
            contradicts: None,
        };
        let e = entry(&p);
        assert!(
            e.ends_with(
                "**Medium** `\\u001b]0;pwned\\u0007src/lib.rs\\u001b[2J:3` — a bug\n  - Why: it breaks\n"
            ),
            "{e}"
        );
    }
}
