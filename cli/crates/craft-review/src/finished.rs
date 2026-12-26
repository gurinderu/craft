//! The finished step: where the report is and the verdict, and what the host files as the run's
//! record beside them — the verdict line as the report shows it, the head and base the run read, the path it was confined to (`path=`, null for the whole change),
//! the findings it reported (severity, file, line, title, tier), the changed files no profile
//! covered and what did not run, the sorting before publication, the findings going against
//! memory and what was posted on the PR ([`crate::publish`]), and what the lenses yielded and
//! verification judged ([`crate::telemetry`]). Refuted findings are left out of `findings`: the
//! run did not report them.

use std::path::Path;

use serde_json::{Value, json};

use crate::report::{self, Tier};
use crate::state::{self, RunState};
use crate::telemetry;

/// The finished step of the run in `dir`, whose verdict is `verdict`.
pub(crate) fn step(dir: &Path, run: &RunState, verdict: &str) -> Value {
    let mut done = json!({
        "run": dir.display().to_string(), "done": true,
        "report": state::report_path(dir).display().to_string(),
        "verdict": verdict, "line": report::verdict_line(run, verdict),
        "repo": run.context.repo,
        "findings": findings(run), "uncovered": run.uncovered, "notRun": run.not_run, "capped": report::capped(run),
        "ledger": run.chain.ledger, "reReview": re_review(run),
        "memory": run.memory.source.record(), "strict": run.context.strict,
        "memorySections": report::memory_sections(run),
        "dimensions": telemetry::dimensions(run), "verification": telemetry::verification(run),
        "lensRounds": telemetry::lens_rounds(run),
    });
    name_chain(&mut done, run);
    if let Some(obj) = done.as_object_mut() {
        let degraded = report::degraded_notes(run);
        if !degraded.is_empty() {
            obj.insert("degraded".into(), json!(degraded));
        }
        obj.extend(telemetry::apart(run));
        // What a narrowing round would have skipped, which the record keeps (realm @nick/craft,
        // node #89).
        if let Some(shadow) = crate::read::shadow::step_field(&run.read.shadow) {
            obj.insert("narrowedShadow".into(), shadow);
        }
        if let Some(apart) = report::unverified::step_field(dir, run) {
            obj.insert("unverifiedLow".into(), apart);
        }
        for (k, v) in crate::publish::finished(run) {
            obj.insert(k.into(), v);
        }
    }
    name_worktree(&mut done, run);
    done
}

/// `step` naming where the run stands in its branch's chain — its round, whether its lenses review
/// less than the whole change (`lensScope`: the fix commits alone, or, for some lenses, only what
/// changed since an incomplete round finished them), the head it read, its base and path, the pull
/// request under review (`pr`) and whether it is a release's (`release`) — which a pending step
/// and a stopped run's record name too: a run stopped and resumed files a record per part, each
/// saying the round it stood in, not a first review's.
pub(crate) fn name_chain(step: &mut Value, run: &RunState) {
    let less = run.context.re_review.is_delta(run.delta) || run.rounds.narrow.narrowed();
    // A round nothing changed before read no fixes: its verdict is the whole chain's, but where the
    // round it takes it from gave it over fixes with nothing in them for a lens.
    let unchanged = run.chain.unchanged.as_ref();
    let delta = unchanged.map_or(less, |u| u.of_fixes);
    let chain = json!({
        "round": run.chain.round.max(1), "lensScope": if delta { "delta" } else { "full" },
        "head": run.diff.head, "base": base(run), "path": run.context.scope,
    });
    if let (Some(obj), Value::Object(chain)) = (step.as_object_mut(), chain) {
        obj.extend(chain);
        // The pull request under review and whether it is a release's, which the record and its
        // index line carry only when there is one (realm @nick/craft, node #763).
        if let Some(pr) = run.chain.pr {
            obj.insert("pr".into(), json!(pr));
        }
        if run.chain.release {
            obj.insert("release".into(), json!(true));
        }
        // A delta read across a merge names its base, which the record keeps (realm @nick/craft,
        // node #923).
        if let Some(across) = &run.diff.across {
            obj.insert("deltaBase".into(), json!(across));
        }
    }
}

/// `step` naming craft's own worktree the run reviews in, when it does (`worktree`).
pub(crate) fn name_worktree(step: &mut Value, run: &RunState) {
    if let (Some(obj), Some(line)) = (step.as_object_mut(), &run.chain.worktree) {
        obj.insert("worktree".into(), json!(line));
    }
}

/// The base the branch is reviewed against: the chain's, which a re-review of the fix commits
/// keeps although its diff starts at the prior round's head.
pub(crate) fn base(run: &RunState) -> &str {
    if run.chain.base.is_empty() {
        &run.diff.base
    } else {
        &run.chain.base
    }
}

/// Where the lines the branch changed start: a delta's synthetic base when it was read across a
/// merge ([`crate::git::across`]) and the chain's base is the delta's own — a `--delta` round,
/// whose chain is measured from the base it was given —; else from where [`base`] and `HEAD`
/// meet — the base as given, not the merge-base the run recorded, as before it, for a comment may
/// come long after the run. A re-review of fix commits publishes on its chain's whole branch.
pub(crate) fn since(run: &RunState) -> crate::git::Since<'_> {
    let own = run.chain.base.is_empty() || run.chain.base == run.diff.base;
    match run.diff.since() {
        crate::git::Since::Commit(s) if own => crate::git::Since::Commit(s),
        crate::git::Since::Commit(_) | crate::git::Since::MergeBase(_) => {
            crate::git::Since::MergeBase(base(run))
        }
    }
}

#[cfg(test)]
mod since_tests;

/// What the record keeps of the round: whether it built on a prior round, which, what its lenses
/// reviewed, and how the prior findings fared.
fn re_review(run: &RunState) -> Value {
    let c = &run.chain;
    let [
        resolved,
        still_open,
        regressed,
        carried,
        unverified,
        retired,
    ] = c.tally();
    let mut out = json!({
        "chained": c.prior.is_some(), "reason": c.unchained,
        "priorRun": c.prior.as_ref().map(|p| &p.dir), "priorRound": c.prior.as_ref().map(|p| p.round),
        "priorHead": c.prior.as_ref().map(|p| &p.head), "scope": run.context.re_review, "rescan": c.rescan,
        "resolved": resolved, "stillOpen": still_open, "regressed": regressed, "carried": carried,
        "unverified": unverified, "retired": retired, "absorbed": c.absorbed, "regressions": c.regressions,
    });
    // What the round did with a chain it did not simply continue, only where there is something
    // to say, so a plain round's record keeps its shape (realm @nick/craft, node #982).
    if let Some(obj) = out.as_object_mut() {
        let cleared = c.cleared();
        if cleared > 0 {
            obj.insert("cleared".into(), json!(cleared));
        }
        if let Some(n) = &c.not_carried {
            obj.insert("notCarried".into(), json!(n));
        }
        if c.prior.as_ref().is_some_and(|p| p.joined) {
            obj.insert("joined".into(), json!(true));
        }
        if c.prior.as_ref().is_some_and(|p| p.incomplete) {
            obj.insert("priorIncomplete".into(), json!(true));
        }
        // The chain was carried over a rebase (realm @nick/craft, node #1059).
        if let Some(r) = c.prior.as_ref().and_then(|p| p.rebased.as_ref()) {
            obj.insert("rebased".into(), json!(r));
        }
        // Nothing changed since the prior round: no lens ran, its verdict stood (realm
        // @nick/craft, node #1054).
        if let Some(u) = &c.unchanged {
            obj.insert("unchanged".into(), json!(u));
        }
        // The periodic re-read ran light, not at the full depth asked (realm @nick/craft, node #1057).
        if c.lightened {
            obj.insert("lightened".into(), json!(true));
        }
        // Carried open with no adjudicator: no fix commit touched them (realm @nick/craft, node
        // #1067).
        let untouched: Vec<Value> = c
            .untouched_open()
            .map(|p| json!({"file": p.row.file, "line": p.row.line, "title": p.row.title}))
            .collect();
        if !untouched.is_empty() {
            obj.insert("untouched".into(), json!(untouched));
        }
    }
    out
}

/// The reported findings, each as the record's ledger keys it.
fn findings(run: &RunState) -> Vec<Value> {
    let text = |f: &Value, k: &str| f.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    run.settled
        .iter()
        .filter(|f| Tier::of(f) != Tier::Refuted)
        .map(|f| {
            json!({
                "severity": text(f, "severity"), "file": text(f, "file"),
                "line": f.get("line").and_then(Value::as_i64).unwrap_or(0),
                "title": text(f, "title"), "ruleId": text(f, "ruleId"), "tier": Tier::of(f).name(),
            })
        })
        .collect()
}
