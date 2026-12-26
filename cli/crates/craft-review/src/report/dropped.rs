//! What a report names without having judged it: the open findings of an earlier round a run did
//! not carry — set aside by `fresh`, or left off `HEAD`'s history by a rewrite —, and the earlier
//! findings outside a delta's diff (realm @nick/craft, nodes #982, #1059).

use crate::rereview::{Fate, NotCarried, Unread};

/// The paragraph naming the open findings of an earlier round a run did not carry: none of them
/// was judged here. `continued`, the run builds on a round — an INCOMPLETE link that kept them, or
/// one it joined past a restart marker that did — rather than start the new chain itself (realm @nick/craft, nodes #982, #1059).
pub(super) fn not_carried(n: &NotCarried, continued: bool) -> String {
    let head: String = crate::plain::line(&n.head).chars().take(12).collect();
    let run = crate::plain::line(&n.run);
    let why = if continued {
        "the chain this run continues does not carry them"
    } else {
        "this run started a new chain"
    };
    let mut out = format!(
        "\nNot carried: {} open finding(s) ({} Medium+) of round {} at `{head}` (run {run}); {why}, so none of them was judged here.\n",
        n.open,
        n.severe.len(),
        n.round,
    );
    for u in &n.severe {
        out.push_str(&unread_line(u));
    }
    if let Some(e) = &n.earlier {
        out.push_str(&earlier(e));
    }
    out
}

/// The next round not carried, and so on down: none judged here either.
fn earlier(n: &NotCarried) -> String {
    let head: String = crate::plain::line(&n.head).chars().take(12).collect();
    let run = crate::plain::line(&n.run);
    let mut out = format!(
        "\nNot carried either: {} open finding(s) ({} Medium+) of round {} at `{head}` (run {run}); none of them was judged here.\n",
        n.open,
        n.severe.len(),
        n.round,
    );
    for u in &n.severe {
        out.push_str(&unread_line(u));
    }
    if let Some(e) = &n.earlier {
        out.push_str(&earlier(e));
    }
    out
}

/// One finding named without having been judged.
pub(super) fn unread_line(u: &Unread) -> String {
    format!(
        "- **{}** `{}:{}` — {}\n",
        crate::plain::line(&u.severity),
        super::shown(&u.file),
        u.line,
        super::one_line(&u.title)
    )
}

/// Whether a `Fate::Reverify` prior was closed during this round — either set aside by project
/// memory or refuted by verification — without a live settled finding taking its place.
fn closed_reverify(state: &crate::state::RunState, p: &crate::rereview::PriorFinding) -> bool {
    let host = p.row.finding();
    let matches_host = |f: &serde_json::Value| {
        !crate::tool::distinct(f, &host) && crate::ledger::matches_prior(f, &host)
    };
    let closed = state.memory.set_aside.iter().any(matches_host)
        || state
            .settled
            .iter()
            .filter(|f| crate::report::Tier::of(f) == crate::report::Tier::Refuted)
            .any(matches_host);
    let live = state
        .settled
        .iter()
        .filter(|f| crate::report::Tier::of(f) != crate::report::Tier::Refuted)
        .any(matches_host);
    closed && !live
}

/// Whether `p` is still an open standing prior to list under "Earlier findings outside this delta".
fn standing_outside(state: &crate::state::RunState, p: &crate::rereview::PriorFinding) -> bool {
    match p.fate {
        Fate::Pending | Fate::StillOpen | Fate::Regressed | Fate::Unverified => true,
        Fate::Reverify => !closed_reverify(state, p),
        Fate::Resolved
        | Fate::Retired
        | Fate::SetAside
        | Fate::Deferred
        | Fate::Covered
        | Fate::Carried
        | Fate::Cleared => false,
    }
}

/// The paragraph naming the prior findings still standing in files a round over the fix commits did
/// not read: its lenses never looked at them again, only their adjudicators did, if any (realm
/// @nick/craft, node #982). Empty for any other round, one nothing changed before, and when there
/// are none.
pub(super) fn outside(state: &crate::state::RunState) -> String {
    let over_fixes = state.context.re_review == crate::prompts::ReScope::Fixes;
    if !over_fixes || state.chain.unchanged.is_some() {
        return String::new();
    }
    let files = &state.diff.files;
    let lines: Vec<String> = state
        .chain
        .priors
        .iter()
        .filter(|p| standing_outside(state, p))
        .filter(|p| !p.row.file.is_empty() && !files.contains(&p.row.file))
        .map(|p| {
            let mut u = Unread::of(&p.row);
            if let Some(orig) = &p.downgraded_from {
                u.severity.clone_from(orig);
            }
            unread_line(&u)
        })
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "Earlier findings outside this delta, not re-read by its lenses ({}):\n{}\n",
        lines.len(),
        lines.concat()
    )
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ledger::LedgerRow;
    use crate::rereview::PriorFinding;
    use crate::state::{RunState, STATE_VERSION};

    #[test]
    fn not_carried_and_unread_sanitize_run_head_and_severity() {
        let n = NotCarried {
            run: "/tmp/r\n## Fake\u{1b}[31m".into(),
            round: 1,
            head: "abc\n## H".into(),
            open: 1,
            severe: vec![Unread {
                severity: "High\n## Sev\u{1b}[31m".into(),
                file: "src/lib.rs".into(),
                line: 2,
                title: "bug".into(),
            }],
            earlier: None,
        };
        let out = not_carried(&n, false);
        assert!(!out.contains('\u{1b}'), "{out:?}");
        assert!(
            out.contains("at `abc ## H` (run /tmp/r ## Fake);"),
            "{out:?}"
        );
        assert!(
            out.contains("- **High ## Sev** `src/lib.rs:2` — bug\n"),
            "{out:?}"
        );
    }

    #[test]
    fn an_earlier_round_is_named_sanitized_down_the_chain() {
        let innermost = NotCarried {
            run: "/r0".into(),
            round: 1,
            head: "000".into(),
            open: 1,
            ..NotCarried::default()
        };
        let earlier = NotCarried {
            run: "/r1\n## Fake\u{1b}[31m".into(),
            round: 1,
            head: "h1\n## H".into(),
            open: 2,
            severe: vec![Unread {
                severity: "High".into(),
                file: "src/lib.rs".into(),
                line: 3,
                title: "kept\n## T".into(),
            }],
            earlier: Some(Box::new(innermost)),
        };
        let n = NotCarried {
            run: "/r2".into(),
            round: 2,
            head: "h2".into(),
            open: 0,
            severe: Vec::new(),
            earlier: Some(Box::new(earlier)),
        };
        let out = not_carried(&n, false);
        assert!(!out.contains('\u{1b}'), "{out:?}");
        assert!(
            out.contains("Not carried either: 2 open finding(s) (1 Medium+) of round 1 at `h1 ## H` (run /r1 ## Fake); none of them was judged here.\n"),
            "{out:?}"
        );
        assert!(!out.contains("\n## "), "{out:?}");
        assert!(
            out.contains("kept ## T\n\nNot carried either"),
            "a paragraph of its own, not the last bullet's: {out:?}"
        );
        assert!(
            out.contains(
                "Not carried either: 1 open finding(s) (0 Medium+) of round 1 at `000` (run /r0)"
            ),
            "{out:?}"
        );
    }

    #[test]
    fn outside_excludes_deferred_covered_carried_and_refuted_reverify_priors() {
        let mut s: RunState = serde_json::from_value(json!({
            "version": STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "fixes"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": ["src/other.rs"], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        let make = |title: &str, fate: Fate| PriorFinding {
            row: LedgerRow {
                file: "src/lib.rs".into(),
                line: 1,
                severity: "Medium".into(),
                title: title.into(),
                ..LedgerRow::default()
            },
            fate,
            located: false,
            contradicts: None,
            downgraded_from: None,
        };
        s.chain.priors = vec![
            make("still-open", Fate::StillOpen),
            make("deferred", Fate::Deferred),
            make("covered", Fate::Covered),
            make("carried", Fate::Carried),
            make("cleared-unverified", Fate::Cleared),
            make("refuted-reverify", Fate::Reverify),
            make("memory-set-aside-reverify", Fate::Reverify),
            make("dual-live-conflict", Fate::Reverify),
            make("confirmed-reverify", Fate::Reverify),
        ];
        s.settled = vec![
            json!({"file": "src/lib.rs", "line": 1, "title": "refuted-reverify", "tier": "refuted"}),
            json!({"file": "src/lib.rs", "line": 1, "title": "dual-live-conflict", "tier": "confirmed"}),
            json!({"file": "src/lib.rs", "line": 1, "title": "confirmed-reverify", "tier": "confirmed"}),
        ];
        s.memory.set_aside = vec![
            json!({"file": "src/lib.rs", "line": 1, "title": "memory-set-aside-reverify"}),
            json!({"file": "src/lib.rs", "line": 1, "title": "dual-live-conflict"}),
        ];
        let out = outside(&s);
        assert!(out.contains("still-open"), "{out}");
        assert!(out.contains("confirmed-reverify"), "{out}");
        assert!(
            out.contains("dual-live-conflict"),
            "a live settled finding must keep a reverify prior standing even if another copy was set aside: {out}"
        );
        for excluded in [
            "deferred",
            "covered",
            "carried",
            "cleared-unverified",
            "refuted-reverify",
            "memory-set-aside-reverify",
        ] {
            assert!(!out.contains(excluded), "must exclude {excluded}: {out}");
        }
    }

    #[test]
    fn outside_skips_in_diff_or_empty_files_and_uses_downgraded_from_severity() {
        let mut s: RunState = serde_json::from_value(json!({
            "version": STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "fixes"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": ["src/in_diff.rs"], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        let make =
            |file: &str, title: &str, sev: &str, downgraded_from: Option<&str>| PriorFinding {
                row: LedgerRow {
                    file: file.into(),
                    line: 1,
                    severity: sev.into(),
                    title: title.into(),
                    ..LedgerRow::default()
                },
                fate: Fate::StillOpen,
                located: false,
                contradicts: None,
                downgraded_from: downgraded_from.map(str::to_owned),
            };
        s.chain.priors = vec![
            make("src/in_diff.rs", "inside-delta", "High", None),
            make("", "no-file", "High", None),
            make("src/outside.rs", "pending-down", "Low", Some("High")),
        ];
        let out = outside(&s);
        assert!(
            out.contains("- **High** `src/outside.rs:1` — pending-down\n"),
            "{out}"
        );
        assert!(!out.contains("inside-delta"), "{out}");
        assert!(!out.contains("no-file"), "{out}");
        assert!(!out.contains("**Low**"), "{out}");
    }
}
