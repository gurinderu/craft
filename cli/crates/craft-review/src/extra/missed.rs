//! The extra lenses that did not run: each named one filed as what the review needed or as a
//! coverage gap, and those a run that ended before its lenses never reached.

use super::{ExitNote, Failed, How};
use crate::state::RunState;

/// Each named lens that did not run: one the run named is what the review needed, as without a
/// list; one the reviewer's allowed list named — refused by its agent file's check, or added by the
/// list alone — a coverage gap, holding the verdict at Warning (realm @nick/craft, node #844).
pub(super) fn file_gaps(run: &mut RunState) {
    let e = &run.extra;
    for x in &e.failed {
        if e.needed(&x.agent) {
            run.not_run.push(format!(
                "extra lens {} -- {}, so its review did not happen",
                x.agent, x.why
            ));
        } else if e.listed.contains(&x.agent) {
            run.capped
                .push(crate::gaps::listed_reviewer(&x.agent, &x.why));
        }
    }
}

/// A run that ended before its lenses: the extra lenses did not run either. A named one is a gap
/// when the diff had something to review; a discovery that never ran is said in the report.
pub(crate) fn not_reached(run: &mut RunState) {
    if run.extra.reached || run.extra.how == How::Off || run.exit.is_none() {
        return;
    }
    run.extra.reached = true;
    run.extra.sought.clear();
    let (reason, needed) = exit_reason(run);
    if needed {
        let why = format!("not run: {reason}");
        let e = &run.extra;
        let named = e.agents.iter().filter(|a| e.named(a)).map(|a| Failed {
            agent: a.clone(),
            why: why.clone(),
        });
        run.extra.failed.extend(named.collect::<Vec<_>>());
    }
    run.extra.exit = Some(ExitNote {
        reason: reason.into(),
        needed,
    });
    file_gaps(run);
}

/// Why the run ended before its lenses, and whether the diff carried anything to review.
pub(super) fn exit_reason(run: &RunState) -> (&'static str, bool) {
    if run.gate.exit().is_some() {
        ("the mechanical gate is red", true)
    } else if run.chain.unchanged.is_some() {
        ("nothing changed since the round it builds on", false)
    } else if run.diff.files.is_empty() {
        ("the diff is empty", false)
    } else if run.exit.as_ref().is_some_and(|e| {
        e.verdict.starts_with("Approve") || e.verdict == crate::coverage::NOTHING_TO_REVIEW_HELD
    }) {
        ("nothing reviewable changed", false)
    } else {
        ("no language profile covers the diff", true)
    }
}
