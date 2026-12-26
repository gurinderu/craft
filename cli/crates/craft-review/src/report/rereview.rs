//! What a report says about the round it was in its branch's chain: which round, what it built on,
//! what its lenses reviewed, and what became of each finding the prior round left.

use craft_kernel::verdict::Severity;

use super::dropped::not_carried;
use crate::prompts::ReScope;
use crate::rereview::interrupted::leaves_no_ledger;
use crate::rereview::{Fate, PriorFinding, resolved_note};
use crate::state::RunState;

/// One line on the round: its number and what it built on and reviewed.
pub(crate) fn rereview_line(state: &RunState) -> String {
    let line = round_line(state);
    match &state.chain.branch_from {
        Some(from) => format!("{line}; {}", crate::plain::line(from)),
        None => line,
    }
}

/// The round's number and what it built on and reviewed.
fn round_line(state: &RunState) -> String {
    let c = &state.chain;
    let Some(prior) = &c.prior else {
        let why = crate::plain::line(c.unchained.as_deref().unwrap_or("no chain was read"));
        return format!("round {}, a first review ({why})", c.round.max(1));
    };
    let short = |sha: &str| crate::plain::line(sha).chars().take(12).collect::<String>();
    let head = short(&prior.head);
    let from = short(prior.read_from());
    let dir = crate::plain::line(&prior.dir);
    if let Some(u) = &c.unchanged {
        return format!(
            "round {} of this branch, which found nothing changed since round {1} at `{head}` (run {dir}): no lens ran; round {1}'s verdict was {2}, and its findings stay as it left them",
            c.round,
            prior.round,
            crate::plain::line(&u.verdict)
        );
    }
    let scope = match (&state.context.re_review, &c.rescan) {
        _ if state.rounds.narrow.narrowed() => format!(
            "its lenses were sent over the {0}, or only over what changed since an earlier round read their part; the lines on this round's lenses say which",
            if state.context.re_review == ReScope::Fixes {
                format!("fix commits since `{from}`")
            } else {
                "whole diff".into()
            }
        ),
        _ if crate::rereview::rebased_exit(state).is_some() => format!(
            "nothing this run reviews came after the rebase, so no lens ran{}",
            if state.chain.owed {
                " and the whole re-read `fullEvery` calls for is left to the next round with something new"
            } else {
                ""
            }
        ),
        (ReScope::Fixes, _) => format!("its lenses reviewed only the fix commits since `{from}`"),
        (_, Some(why)) => format!(
            "its lenses reviewed the whole diff again: {}",
            crate::plain::line(why)
        ),
        (_, None) => "its lenses reviewed the whole diff again".into(),
    };
    let mut line = format!(
        "round {} of this branch, building on round {} at `{head}` (run {dir}); {scope}",
        c.round, prior.round
    );
    if c.lightened {
        line.push_str("; this periodic re-read ran at light depth, not the full depth asked");
    }
    if prior.incomplete {
        line.push_str(&format!(
            "; round {} ended INCOMPLETE, so what its lenses had not finished is read again and its findings are carried as it left them, each open one a verifier had checked judged again, touched by a commit since or not",
            prior.round
        ));
        if let Some(why) = state.rounds.narrow.held() {
            line.push_str(&format!(
                "; every lens read the whole range again: {}",
                crate::plain::line(why)
            ));
        }
    }
    if let Some(r) = &prior.rebased {
        line.push_str(&crate::rereview::rebased_said(
            r,
            prior.round,
            state.context.re_review,
        ));
    }
    if prior.joined {
        line.push_str(&format!(
            "; `fresh` was asked, but this delta starts at the head of a round of this branch, so it continues the branch's chain from its newest round, round {}, and takes up again what the chain left open",
            prior.round
        ));
    }
    line
}

fn label(fate: Fate) -> Option<&'static str> {
    Some(match fate {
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
        Fate::Cleared => return None,
    })
}

/// How many open rounds trigger the stagnation tag and callout on a gating prior.
const STAGNATION_ROUNDS: u32 = 3;

/// Whether the ledger the run leaves its branch's next round counts this round among those its open
/// priors stayed open for: not one that ends INCOMPLETE, nor one that leaves none
/// ([`leaves_no_ledger`]). One that found nothing changed judges no prior, so it has none to count
/// for ([`PriorFinding::gates`]).
fn counts_itself(state: &RunState) -> bool {
    !leaves_no_ledger(state) && !super::incomplete(state, &super::verdict(state))
}

/// The number of rounds a gating prior at Medium or above has stayed open, as the ledger its next
/// round reads counts them (this one too when it is `counted`, [`counts_itself`]), once it reaches
/// [`STAGNATION_ROUNDS`]; `None` for non-gating priors, `Low`/`Info` priors, or earlier rounds.
fn stagnant_rounds(p: &PriorFinding, counted: bool) -> Option<u32> {
    if !p.gates() {
        return None;
    }
    let severity = p.downgraded_from.as_deref().unwrap_or(&p.row.severity);
    if Severity::parse_ascii_ci(severity).is_none_or(|s| s < Severity::Medium) {
        return None;
    }
    let before = p.row.rounds_open.max(1);
    let open_rounds = before.saturating_add(u32::from(counted));
    (open_rounds >= STAGNATION_ROUNDS).then_some(open_rounds)
}

fn entry(p: &PriorFinding, untouched: bool, counted: bool) -> Option<String> {
    let p = &p.at_stop();
    let r = &p.row;
    let what = if untouched && p.fate == Fate::StillOpen {
        "Still open (not judged again: no fix commit touched it)"
    } else if p.fate == Fate::Reverify && r.tier == "unverified" {
        "Never judged by the verifiers of the INCOMPLETE round that found it: verified anew as this round's finding"
    } else {
        label(p.fate)?
    };
    let stagnant =
        stagnant_rounds(p, counted).map_or_else(String::new, |n| format!(" (open for {n} rounds)"));
    let mut e = format!(
        "- {}: **{}** `{}:{}` — {}{}\n",
        what,
        crate::plain::line(&r.severity),
        super::shown(&r.file),
        r.line,
        super::one_line(&r.title),
        stagnant,
    );
    if p.fate != Fate::Resolved {
        e.push_str(&format!("  - Why: {}\n", super::one_line(&r.why)));
    } else if let Some(note) = resolved_note(&r.why) {
        e.push_str(&format!("  - Adjudicator: {}\n", super::one_line(note)));
    }
    Some(e)
}

/// The report's re-review section: the round, and each prior finding with its fate; the still
/// open and regressed ones hold the verdict by their severity, as a new confirmed finding would.
pub(crate) fn section(state: &RunState) -> String {
    let c = &state.chain;
    let mut out = format!("## Re-review\n\nThis is {}.\n", rereview_line(state));
    if c.prior.is_none() {
        if let Some(n) = &c.not_carried {
            out.push_str(&not_carried(n, false));
        }
        out.push('\n');
        return out;
    }
    let [resolved, open, regressed, carried, unverified, retired] = c.tally();
    out.push_str(&format!(
        "\nThe prior round's findings: {resolved} resolved, {open} still open, {regressed} regressed, {carried} carried, {unverified} carried unverified, {retired} retired; {} tombstone(s) of resolved or retired findings carried. Still-open and regressed ones count toward the verdict by their severity.\n\n",
        c.tombstones.len()
    ));
    let quiet = c.untouched_open().count();
    if quiet > 0 {
        let (was, it) = if quiet == 1 {
            ("was", "it")
        } else {
            ("were", "them")
        };
        out.push_str(&format!(
            "{quiet} of the still-open ones {was} carried without an adjudicator, as the prior round left {it}: no fix commit touched the file or, by the agent asked, the finding.\n\n",
        ));
    }
    let cleared = c.cleared();
    if cleared > 0 {
        let (was, their) = if cleared == 1 {
            ("was", "its")
        } else {
            ("were", "their")
        };
        out.push_str(&format!(
            "{cleared} unverified prior finding(s) {was} not re-reported when {their} lens re-read cleanly and {was} dropped from the ledger.\n\n",
        ));
    }
    let counted = counts_itself(state);
    let stagnant = c
        .priors
        .iter()
        .filter(|p| stagnant_rounds(p, counted).is_some())
        .count();
    if stagnant > 0 {
        let (finding, them) = if stagnant == 1 {
            ("finding has", "it")
        } else {
            ("findings have", "them")
        };
        out.push_str(&format!(
            "Stagnation warning: {stagnant} gating prior {finding} stayed open for {STAGNATION_ROUNDS}+ rounds — before repeating another fix loop on {them}, consider simplifying the fix, reconsidering the invariant, recording a project decision via `craft:memory`, or escalating to the owner.\n\n",
        ));
    }
    let mut listed = false;
    for (i, p) in c.priors.iter().enumerate() {
        if let Some(e) = entry(p, c.untouched.contains(&i), counted) {
            out.push_str(&e);
            listed = true;
        }
    }
    if listed {
        out.push('\n');
    }
    // Kept by the INCOMPLETE link this round builds on, or past the restart marker it stepped over
    // to join its chain (realm @nick/craft, node #1059).
    if let Some(n) = &c.not_carried {
        out.push_str(&not_carried(n, true));
        out.push('\n');
    }
    out.push_str(&super::dropped::outside(state));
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
            downgraded_from: None,
        };
        let e = entry(&p, false, true).unwrap();
        assert!(
            e.ends_with(
                "**Medium** `\\u001b]0;pwned\\u0007src/lib.rs\\u001b[2J:3` — a bug\n  - Why: it breaks\n"
            ),
            "{e}"
        );
    }

    #[test]
    fn round_line_and_entry_sanitize_dir_head_from_and_severity() {
        let mut s: RunState = serde_json::from_value(serde_json::json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "fixes"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        s.chain.round = 2;
        s.chain.prior = Some(crate::rereview::PriorRun {
            dir: "/tmp/run\n## Injected\u{1b}[31m".into(),
            round: 1,
            head: "abc\n## H".into(),
            since: "def\n## F".into(),
            ..crate::rereview::PriorRun::default()
        });
        let line = round_line(&s);
        assert!(!line.contains('\n') && !line.contains('\u{1b}'), "{line:?}");
        assert!(line.contains("at `abc ## H`"), "{line}");
        assert!(line.contains("since `def ## F`"), "{line}");
        assert!(line.contains("(run /tmp/run ## Injected)"), "{line}");
        s.chain.unchanged = Some(crate::rereview::unchanged::Unchanged {
            verdict: "Block\n## V\u{1b}[31m".into(),
            ..crate::rereview::unchanged::Unchanged::default()
        });
        assert_eq!(
            round_line(&s),
            "round 2 of this branch, which found nothing changed since round 1 at `abc ## H` (run /tmp/run ## Injected): no lens ran; round 1's verdict was Block ## V, and its findings stay as it left them"
        );
        let p = PriorFinding {
            row: LedgerRow {
                file: "src/lib.rs".into(),
                line: 1,
                severity: "High\n## Fake\u{1b}[31m".into(),
                title: "bug".into(),
                ..LedgerRow::default()
            },
            fate: Fate::StillOpen,
            located: false,
            contradicts: None,
            downgraded_from: None,
        };
        let e = entry(&p, false, true).unwrap();
        assert!(e.contains("**High ## Fake**"), "{e:?}");
        assert!(!e.contains('\u{1b}'), "{e:?}");
    }

    /// A round building on an INCOMPLETE link that kept the summary of findings a rewrite left
    /// off the history names them again, saying none was judged (realm @nick/craft, node #1059).
    #[test]
    fn a_round_on_a_link_that_kept_unjudged_findings_names_them_again() {
        let mut s: RunState = serde_json::from_value(serde_json::json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "fixes"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        s.chain.round = 3;
        s.chain.prior = Some(crate::rereview::PriorRun {
            dir: "/runs/r2".into(),
            round: 2,
            head: "def".into(),
            incomplete: true,
            ..crate::rereview::PriorRun::default()
        });
        s.chain.not_carried = Some(crate::rereview::NotCarried {
            run: "/runs/r1".into(),
            round: 1,
            head: "0123456789abcdef".into(),
            open: 2,
            severe: vec![crate::rereview::Unread {
                severity: "High".into(),
                file: "src/lib.rs".into(),
                line: 1,
                title: "X: f returns 1".into(),
            }],
            earlier: None,
        });
        let out = section(&s);
        assert!(
            out.contains("Not carried: 2 open finding(s) (1 Medium+) of round 1 at `0123456789ab` (run /runs/r1); the chain this run continues does not carry them, so none of them was judged here.\n"),
            "{out}"
        );
        assert!(
            out.contains("- **High** `src/lib.rs:1` — X: f returns 1\n"),
            "{out}"
        );
    }

    #[test]
    fn rereview_line_sanitizes_unchained_and_branch_from() {
        let mut s: RunState = serde_json::from_value(serde_json::json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "first"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        s.chain.unchained = Some("fresh\n## Forged\u{1b}[31m".into());
        s.chain.branch_from = Some("PR #9\n## Branch\u{1b}[31m".into());
        let line = rereview_line(&s);
        assert!(!line.contains('\n') && !line.contains('\u{1b}'), "{line:?}");
        assert_eq!(
            line,
            "round 1, a first review (fresh ## Forged); PR #9 ## Branch"
        );
    }

    #[test]
    fn cleared_unverified_priors_are_noted_without_being_listed_as_carried_unverified() {
        let mut s: RunState = serde_json::from_value(serde_json::json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "rescan"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        s.chain.round = 2;
        s.chain.prior = Some(crate::rereview::PriorRun {
            dir: "/runs/r1".into(),
            round: 1,
            head: "abc".into(),
            ..crate::rereview::PriorRun::default()
        });
        let cleared = |title: &str| PriorFinding {
            row: LedgerRow {
                file: "AGENTS.md".into(),
                line: 6,
                severity: "Low".into(),
                tier: "unverified".into(),
                disposition: "open".into(),
                title: title.into(),
                ..LedgerRow::default()
            },
            fate: Fate::Cleared,
            located: false,
            contradicts: None,
            downgraded_from: None,
        };

        // Zero cleared: no cleared sentence.
        assert!(!section(&s).contains("dropped from the ledger"));

        // One cleared alone: singular wording, no bullet, no triple newline.
        s.chain.priors = vec![cleared("one")];
        let one = section(&s);
        assert!(
            one.contains("1 unverified prior finding(s) was not re-reported when its lens re-read cleanly and was dropped from the ledger.\n\n"),
            "{one}"
        );
        assert!(
            !one.contains("Carried unverified") && !one.contains("\n\n\n"),
            "{one}"
        );

        // Two cleared beside one still-open: plural wording, still-open bullet ends with blank line.
        s.chain.priors.push(cleared("two"));
        s.chain.priors.push(PriorFinding {
            row: LedgerRow {
                file: "src/lib.rs".into(),
                line: 1,
                severity: "High".into(),
                tier: "confirmed".into(),
                disposition: "open".into(),
                title: "open bug".into(),
                why: "still broken".into(),
                ..LedgerRow::default()
            },
            fate: Fate::StillOpen,
            located: false,
            contradicts: None,
            downgraded_from: None,
        });
        let two = section(&s);
        assert!(
            two.contains("2 unverified prior finding(s) were not re-reported when their lens re-read cleanly and were dropped from the ledger.\n\n"),
            "{two}"
        );
        assert!(
            two.contains(
                "- Still open: **High** `src/lib.rs:1` — open bug\n  - Why: still broken\n\n"
            ),
            "{two}"
        );
        assert!(!two.contains("Carried unverified"), "{two}");
    }

    #[test]
    fn stagnation_tag_and_warning_fire_only_for_gating_priors_at_three_or_more_rounds() {
        let base_state = || {
            let mut s: RunState = serde_json::from_value(serde_json::json!({
                "version": crate::state::STATE_VERSION,
                "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "fixes"},
                "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
                "tracks": [], "light": false, "phase": "done", "tasks": [],
                "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
                "findings": [], "settled": [], "notes": [], "notRun": []
            }))
            .unwrap();
            s.chain.round = 3;
            s.chain.prior = Some(crate::rereview::PriorRun {
                dir: "/runs/r2".into(),
                round: 2,
                head: "abc".into(),
                ..crate::rereview::PriorRun::default()
            });
            s
        };
        let prior =
            |title: &str, severity: &str, rounds_open: u32, fate: Fate, tier: &str| PriorFinding {
                row: LedgerRow {
                    file: "src/lib.rs".into(),
                    line: 1,
                    severity: severity.into(),
                    tier: tier.into(),
                    disposition: "open".into(),
                    title: title.into(),
                    why: "still broken".into(),
                    rounds_open,
                    ..LedgerRow::default()
                },
                fate,
                located: false,
                contradicts: None,
                downgraded_from: None,
            };

        // open_rounds == 2 (rounds_open == 0 or 1): no tag, no stagnation warning.
        for r in [0, 1] {
            let mut s = base_state();
            s.chain.priors = vec![prior("bug", "High", r, Fate::StillOpen, "confirmed")];
            let out = section(&s);
            assert!(!out.contains("(open for"), "r={r}: {out}");
            assert!(!out.contains("Stagnation warning"), "r={r}: {out}");
        }

        // Non-gating priors and Low/Info/unknown confirmed priors never trigger stagnation.
        let mut s = base_state();
        s.chain.priors = vec![
            prior("res", "High", 5, Fate::Resolved, "confirmed"),
            prior("unver", "High", 5, Fate::Unverified, "unverified"),
            prior("unver-open", "High", 5, Fate::StillOpen, "unverified"),
            prior("low-prior", "Low", 5, Fate::StillOpen, "confirmed"),
            prior("info-prior", "Info", 5, Fate::Regressed, "confirmed"),
            prior("unknown-sev", "Bogus", 5, Fate::StillOpen, "confirmed"),
        ];
        let out = section(&s);
        assert!(!out.contains("(open for"), "{out}");
        assert!(!out.contains("Stagnation warning"), "{out}");

        // Single Medium gating prior at rounds_open == 2 -> open_rounds == 3 (singular wording).
        let mut s = base_state();
        s.chain.priors = vec![prior("stuck", "Medium", 2, Fate::StillOpen, "confirmed")];
        let one = section(&s);
        assert!(
            one.contains("- Still open: **Medium** `src/lib.rs:1` — stuck (open for 3 rounds)\n"),
            "{one}"
        );
        assert!(
            one.contains(
                "Stagnation warning: 1 gating prior finding has stayed open for 3+ rounds"
            ),
            "{one}"
        );
        assert!(one.contains("craft:memory"), "{one}");

        // Two gating priors (rounds_open == 2 StillOpen, rounds_open == 3 Regressed) -> plural wording.
        let mut s = base_state();
        s.chain.priors = vec![
            prior("stuck-a", "High", 2, Fate::StillOpen, "confirmed"),
            prior("stuck-b", "Critical", 3, Fate::Regressed, "confirmed"),
        ];
        let two = section(&s);
        assert!(two.contains("stuck-a (open for 3 rounds)\n"), "{two}");
        assert!(two.contains("stuck-b (open for 4 rounds)\n"), "{two}");
        assert!(
            two.contains(
                "Stagnation warning: 2 gating prior findings have stayed open for 3+ rounds"
            ),
            "{two}"
        );
    }

    /// A round that ends INCOMPLETE does not count itself: its ledger leaves the count as it was,
    /// and the report says the ledger's. Nor does a red-gated one, finished or stopped: it leaves
    /// none, and the next round reads the count of the one before it.
    #[test]
    fn the_rounds_a_prior_stayed_open_are_those_its_ledger_counts() {
        let state = |rounds_open: u32| {
            let mut s: RunState = serde_json::from_value(serde_json::json!({
                "version": crate::state::STATE_VERSION,
                "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "fixes"},
                "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
                "tracks": [], "light": false, "phase": "done", "tasks": [],
                "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
                "findings": [], "settled": [], "notes": [], "notRun": []
            }))
            .unwrap();
            s.chain.prior = Some(crate::rereview::PriorRun::default());
            s.chain.priors = vec![PriorFinding {
                row: LedgerRow {
                    severity: "High".into(),
                    tier: "confirmed".into(),
                    title: "stuck".into(),
                    rounds_open,
                    ..LedgerRow::default()
                },
                fate: Fate::StillOpen,
                located: false,
                contradicts: None,
                downgraded_from: None,
            }];
            s
        };
        let incomplete = |s: &mut RunState| s.not_run.push("a lens".into());
        let finished = |_: &mut RunState| {};
        let red = |s: &mut RunState| {
            s.gate.tracks.push(crate::gate::Track {
                profile: "rust".into(),
                status: crate::gate::Status::Fail,
                failed_checks: vec!["clippy".into()],
                ..crate::gate::Track::default()
            });
        };
        let red_stopped = |s: &mut RunState| {
            red(s);
            incomplete(s);
        };
        for (what, end, rounds_open, said) in [
            ("finished", &finished as &dyn Fn(&mut RunState), 2, Some(3)),
            ("finished", &finished, 3, Some(4)),
            ("INCOMPLETE", &incomplete, 2, None),
            ("INCOMPLETE", &incomplete, 3, Some(3)),
            ("red-gated", &red, 2, None),
            ("red-gated", &red, 3, Some(3)),
            ("red-gated and stopped", &red_stopped, 2, None),
            ("red-gated and stopped", &red_stopped, 3, Some(3)),
        ] {
            let mut s = state(rounds_open);
            end(&mut s);
            let out = section(&s);
            let tag = said.map(|n| format!("stuck (open for {n} rounds)\n"));
            assert_eq!(out.contains("(open for"), tag.is_some(), "{what}: {out}");
            assert!(out.contains(&tag.unwrap_or_default()), "{what}: {out}");
            assert_eq!(
                out.contains("Stagnation warning"),
                said.is_some(),
                "{what}: {out}"
            );
        }
    }

    #[test]
    fn pending_downgrade_renders_original_severity_in_report_section() {
        let mut s: RunState = serde_json::from_value(serde_json::json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "fixes"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "red-team", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        s.chain.round = 3;
        s.chain.prior = Some(crate::rereview::PriorRun {
            dir: "/runs/r2".into(),
            round: 2,
            head: "abc".into(),
            ..crate::rereview::PriorRun::default()
        });
        let pending = |title: &str, lowered: &str, orig: &str| PriorFinding {
            row: LedgerRow {
                file: "src/lib.rs".into(),
                line: 1,
                severity: lowered.into(),
                tier: "confirmed".into(),
                disposition: "open".into(),
                title: title.into(),
                why: format!(
                    "still broken — fix incomplete (severity lowered from {orig} to {lowered}): edge"
                ),
                rounds_open: 3,
                ..LedgerRow::default()
            },
            fate: Fate::StillOpen,
            located: false,
            contradicts: None,
            downgraded_from: Some(orig.into()),
        };
        s.chain.priors = vec![
            pending("pending-down", "Low", "High"),
            pending("pending-crit", "High", "Critical"),
        ];
        s.not_run.push("stopped on a limit".into());
        let out = section(&s);
        assert!(
            out.contains(
                "- Still open: **High** `src/lib.rs:1` — pending-down (open for 3 rounds)\n"
            ),
            "{out}"
        );
        assert!(
            out.contains(
                "- Still open: **Critical** `src/lib.rs:1` — pending-crit (open for 3 rounds)\n"
            ),
            "{out}"
        );
        assert!(!out.contains("**Low**"), "{out}");
        assert!(!out.contains("severity lowered from"), "{out}");
        assert_eq!(
            out.matches("  - Why: still broken — fix incomplete (severity lowering UNVERIFIED: the round ended before its red team settled it): edge\n").count(),
            2,
            "{out}"
        );
        assert!(
            out.contains(
                "Stagnation warning: 2 gating prior findings have stayed open for 3+ rounds"
            ),
            "{out}"
        );
    }
}
