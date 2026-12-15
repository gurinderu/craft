//! What a report says about the round it was in its branch's chain: which round, what it built on,
//! what its lenses reviewed, and what became of each finding the prior round left.

use crate::prompts::ReScope;
use crate::rereview::{Fate, NotCarried, PriorFinding, Unread, resolved_note};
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
    let short = |sha: &str| sha.get(..12).unwrap_or(sha).to_owned();
    let head = short(&prior.head);
    let from = short(prior.read_from());
    let scope = match (&state.context.re_review, &c.rescan) {
        (ReScope::Fixes, _) => format!("its lenses reviewed only the fix commits since `{from}`"),
        (_, Some(why)) => format!("its lenses reviewed the whole diff again: {why}"),
        (_, None) => "its lenses reviewed the whole diff again".into(),
    };
    let mut line = format!(
        "round {} of this branch, building on round {} at `{head}` (run {}); {scope}",
        c.round, prior.round, prior.dir
    );
    if prior.incomplete {
        line.push_str(&format!(
            "; round {} ended INCOMPLETE, so what its lenses had not finished is read again and its findings are carried as it left them",
            prior.round
        ));
    }
    if prior.joined {
        line.push_str(&format!(
            "; `fresh` was asked, but this delta starts at round {}'s head, so it continues that round's chain and judges again what it left open",
            prior.round
        ));
    }
    line
}

/// The paragraph naming the open findings of the branch's newest round a `fresh` run did not
/// carry: none of them was judged here (realm @nick/craft, node #982).
fn not_carried(n: &NotCarried) -> String {
    let head = n.head.get(..12).unwrap_or(&n.head);
    let mut out = format!(
        "\nNot carried: {} open finding(s) ({} Medium+) of round {} at `{head}` (run {}); this run started a new chain, so none of them was judged here.\n",
        n.open,
        n.severe.len(),
        n.round,
        n.run
    );
    for u in &n.severe {
        out.push_str(&unread_line(u));
    }
    out
}

/// One finding named without having been judged.
pub(super) fn unread_line(u: &Unread) -> String {
    format!(
        "- **{}** `{}:{}` — {}\n",
        u.severity,
        super::shown(&u.file),
        u.line,
        super::one_line(&u.title)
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
    } else if let Some(note) = resolved_note(&r.why) {
        e.push_str(&format!("  - Adjudicator: {}\n", super::one_line(note)));
    }
    e
}

/// The report's re-review section: the round, and each prior finding with its fate; the still
/// open and regressed ones hold the verdict by their severity, as a new confirmed finding would.
pub(crate) fn section(state: &RunState) -> String {
    let c = &state.chain;
    let mut out = format!("## Re-review\n\nThis is {}.\n", rereview_line(state));
    if c.prior.is_none() {
        if let Some(n) = &c.not_carried {
            out.push_str(&not_carried(n));
        }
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
    out.push_str(&super::delta::outside(state));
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
