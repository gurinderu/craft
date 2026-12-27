//! The red team on a prior Critical or High finding its adjudicator called resolved, as the
//! adjudicate track of `integrations/shared/review-adjudicate-priors.mjs` sends it (`shouldRedTeam`,
//! `classifyRedTeam` in `integrations/shared/review-adjudicate.mjs`), or still broken at a lower
//! severity (`residualSeverity`): an independent agent that never sees the adjudicator's verdict
//! attacks the fix under the invariant it named. A concrete attack reopens a resolved finding, and
//! raises a lowered one unless it shows nothing worse than the adjudicator did. A red team that died, or whose answer is invalid — no verdict, or defeat with no attack —
//! leaves a resolved finding resolved on the adjudicator's own attack pass; a lowered one gets its
//! original severity back, with what is still broken and a mark that sends it to an adjudicator
//! again next round. Both are said in the notes.

use craft_kernel::verdict::Severity;
use craft_store::js::JsStr;
use serde_json::Value;

use super::judge::{downgraded_high, field, residual_downgrade};
use super::{Chain, Fate, PriorFinding};
use crate::absorbed::base_why;
use crate::agent::Model;
use crate::content::{self, ContentError};
use crate::prompts::{self, PromptContext};
use crate::state::{Task, TaskKind, TaskState};

/// The answer a task gave, when it gave a valid one.
fn answered(t: &Task) -> Option<&Value> {
    t.answer.as_ref().filter(|_| t.state == TaskState::Answered)
}

/// Whether a severity is Critical or High, case and spacing aside (`isHighSeverity`).
fn high(severity: &str) -> bool {
    matches!(
        severity.js_trim().to_lowercase().as_str(),
        "critical" | "high"
    )
}

/// One red team per Critical or High prior whose adjudicator among `tasks` either answered a clean
/// `resolved` (no attack of its own) or lowered its severity via `residualSeverity`,
/// on `model`, the plan's lens model as the engine asks it (`adjudModel`). Built before the
/// answers move the priors, so each names the line, original severity, and rationale its
/// adjudicator was asked about.
///
/// # Errors
/// When the prompt cannot be rendered or the schema read.
pub fn tasks(
    ctx: &PromptContext,
    chain: &Chain,
    tasks: &[Task],
    model: Model,
) -> Result<Vec<Task>, ContentError> {
    let mut out = Vec::new();
    for t in tasks {
        let TaskKind::Adjudicate { prior } = t.kind else {
            continue;
        };
        let (Some(p), Some(a)) = (chain.priors.get(prior), answered(t)) else {
            continue;
        };
        let original_severity = p.downgraded_from.as_deref().unwrap_or(&p.row.severity);
        let clean_resolved =
            field(a, "status") == "resolved" && prompts::sanitize(field(a, "attack")).is_empty();
        let downgraded = downgraded_high(original_severity, a).is_some();
        if !(clean_resolved && high(original_severity) || downgraded) {
            continue;
        }
        let mut shown = p.row.clone();
        original_severity.clone_into(&mut shown.severity);
        out.push(Task::new(
            format!("red-team-{prior}"),
            format!(
                "redteam:{}:{}",
                crate::plain::visible(&p.row.file),
                p.row.line
            ),
            prompts::red_team_prompt(ctx, &shown, field(a, "invariant"))?,
            model,
            content::schema("attack")?,
            TaskKind::RedTeam { prior },
        ));
    }
    Ok(out)
}

/// Applies a concrete red-team `attack` against a Critical/High prior whose adjudicator lowered
/// its severity (`orig`). Returns `true` when red-team overturned the downgrade
/// (restoring `orig` or raising above the adjudicator's residual severity); returns `false` when
/// red-team's own `residualSeverity` is no worse than what the adjudicator already confirmed.
fn apply_downgraded_attack(p: &mut PriorFinding, orig: String, a: &Value, attack: &str) -> bool {
    let adj_sev = Severity::parse(&p.row.severity);
    let tagged = if let Some((old, rt_sev)) = residual_downgrade(&orig, a) {
        if adj_sev.is_some_and(|adj| rt_sev <= adj) {
            return false;
        }
        rt_sev.as_str().clone_into(&mut p.row.severity);
        format!(
            "(red-team, severity lowered from {} to {}) {attack}",
            old.as_str(),
            rt_sev.as_str()
        )
    } else {
        p.row.severity = orig;
        format!("(red-team) {attack}")
    };
    let attack = prompts::sanitize(&tagged);
    let marker = if p.fate == Fate::Regressed {
        "REGRESSED after fix"
    } else {
        "fix incomplete"
    };
    p.row.why = format!("{} — {marker}: {attack}", base_why(&p.row.why));
    true
}

/// Takes the red teams' answers among `tasks` into the chain's priors: a concrete attack reopens a
/// resolved prior still open, or overturns an adjudicator's `residualSeverity` downgrade of a
/// Critical/High prior when red-team proves a worse defect than the downgraded severity. A dead or
/// invalid red team takes such a downgrade back ([`PriorFinding::revert_downgrade`]) and leaves a
/// resolved prior resolved. Returns the notes of what the red teams did.
pub fn take(chain: &mut Chain, tasks: &[Task]) -> Vec<String> {
    let mut notes = Vec::new();
    let [mut overturned, mut died, mut invalid] = [0; 3];
    let [mut resolved_ran, mut downgraded_ran] = [0; 2];
    let mut reopened = Vec::new();
    for t in tasks {
        let TaskKind::RedTeam { prior } = t.kind else {
            continue;
        };
        let Some(p) = chain.priors.get_mut(prior) else {
            continue;
        };
        let is_resolved = p.fate == Fate::Resolved;
        let is_downgraded = matches!(p.fate, Fate::StillOpen | Fate::Regressed)
            && p.downgraded_from.as_deref().is_some_and(high);
        if !is_resolved && !is_downgraded {
            continue;
        }
        if is_resolved {
            resolved_ran += 1;
        } else {
            downgraded_ran += 1;
        }
        let at = format!("{}:{}", p.row.file, p.row.line);
        let Some(a) = answered(t) else {
            died += 1;
            if let Some((orig, lowered)) = p.revert_downgrade("its red team died") {
                notes.push(format!(
                    "the red team for {at} died — unverified severity downgrade from {orig} to {lowered} reverted; keeping {orig}"
                ));
            } else {
                notes.push(format!("the red team for {at} died — \"resolved\" stands on the adjudicator's own attack pass only"));
            }
            continue;
        };
        if a.get("defeated") == Some(&Value::Bool(false)) {
            p.downgraded_from = None;
            continue;
        }
        let attack = prompts::sanitize(field(a, "attack"));
        if a.get("defeated") != Some(&Value::Bool(true)) || attack.is_empty() {
            invalid += 1;
            let how = if a.get("defeated") == Some(&Value::Bool(true)) {
                "claimed defeat with NO attack"
            } else {
                "did not say whether it defeated the fix"
            };
            if let Some((orig, lowered)) = p.revert_downgrade("its red team's answer was invalid") {
                notes.push(format!(
                    "the red team for {at} {how} — invalid verdict discarded; unverified severity downgrade from {orig} to {lowered} reverted, keeping {orig}"
                ));
            } else {
                notes.push(format!(
                    "the red team for {at} {how} — invalid verdict discarded, keeping resolved"
                ));
            }
            continue;
        }
        if let Some(orig) = p.downgraded_from.take() {
            if apply_downgraded_attack(p, orig, a, &attack) {
                overturned += 1;
                reopened.push(prior);
            }
            continue;
        }
        overturned += 1;
        let tagged = match residual_downgrade(&p.row.severity, a) {
            Some((old, new)) => {
                new.as_str().clone_into(&mut p.row.severity);
                format!(
                    "(red-team, severity lowered from {} to {}) {attack}",
                    old.as_str(),
                    new.as_str()
                )
            }
            None => format!("(red-team) {attack}"),
        };
        let attack = prompts::sanitize(&tagged);
        p.row.why = format!("{} — fix incomplete: {attack}", base_why(&p.row.why));
        p.fate = Fate::StillOpen;
        reopened.push(prior);
    }
    chain.reopened.extend(reopened);
    let ran = resolved_ran + downgraded_ran;
    if ran > 0 {
        let summary = match (resolved_ran > 0, downgraded_ran > 0) {
            (true, false) => format!(
                "red team: {ran} resolved Critical/High prior(s) attacked — {overturned} overturned (still open), {died} red team(s) died, {invalid} invalid"
            ),
            (false, true) => format!(
                "red team: {ran} downgraded Critical/High prior(s) attacked — {overturned} overturned, {died} red team(s) died, {invalid} invalid"
            ),
            _ => format!(
                "red team: {ran} resolved/downgraded Critical/High prior(s) attacked — {overturned} overturned, {died} red team(s) died, {invalid} invalid"
            ),
        };
        notes.push(summary);
    }
    notes
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{take, tasks};
    use crate::absorbed::{base_why, unsettled};
    use crate::agent::Model;
    use crate::content;
    use crate::ledger::LedgerRow;
    use crate::prompts::{PromptContext, sanitize};
    use crate::report;
    use crate::rereview::{Chain, Fate, PriorFinding, PriorRun, judge, ledger};
    use crate::state::{Phase, RunState, Task, TaskKind, TaskState};

    fn high_prior(fate: Fate, severity: &str, downgraded_from: Option<&str>) -> PriorFinding {
        PriorFinding {
            row: LedgerRow {
                file: "src/lib.rs".into(),
                line: 5,
                severity: severity.into(),
                tier: "confirmed".into(),
                disposition: "open".into(),
                rule_id: "R1".into(),
                title: "bug".into(),
                why: "core defect".into(),
                rounds_open: 1,
                ..LedgerRow::default()
            },
            fate,
            located: true,
            contradicts: None,
            downgraded_from: downgraded_from.map(str::to_owned),
        }
    }

    fn chain_with(priors: Vec<PriorFinding>) -> Chain {
        Chain {
            round: 2,
            prior: Some(PriorRun {
                dir: "/r1".into(),
                round: 1,
                head: "abc".into(),
                ..PriorRun::default()
            }),
            priors,
            ..Chain::default()
        }
    }

    fn resolved_high() -> Chain {
        chain_with(vec![high_prior(Fate::Resolved, "High", None)])
    }

    fn state_with(chain: Chain) -> RunState {
        let mut state: RunState = serde_json::from_value(json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "rescan"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        state.chain = chain;
        state
    }

    fn adj_task(prior: usize, answer: serde_json::Value) -> Task {
        let schema = content::schema("adjudicate").unwrap();
        craft_step::validate::check(&schema, Some(&answer)).unwrap();
        let mut t = Task::new(
            format!("adjudicate-{prior}"),
            "a".into(),
            "p".into(),
            Model::Opus,
            schema,
            TaskKind::Adjudicate { prior },
        );
        t.state = TaskState::Answered;
        t.answer = Some(answer);
        t
    }

    fn attack_task(prior: usize, answer: serde_json::Value) -> Task {
        let schema = content::schema("attack").unwrap();
        craft_step::validate::check(&schema, Some(&answer)).unwrap();
        let mut t = Task::new(
            format!("red-team-{prior}"),
            "rt".into(),
            "p".into(),
            Model::Opus,
            schema,
            TaskKind::RedTeam { prior },
        );
        t.state = TaskState::Answered;
        t.answer = Some(answer);
        t
    }

    fn dead_attack_task(prior: usize) -> Task {
        let mut t = Task::new(
            format!("red-team-{prior}"),
            "rt".into(),
            "p".into(),
            Model::Opus,
            content::schema("attack").unwrap(),
            TaskKind::RedTeam { prior },
        );
        t.state = TaskState::Failed;
        t
    }

    #[test]
    fn attack_schema_accepts_valid_residual_severity_and_rejects_invalid_values() {
        let schema = content::schema("attack").unwrap();
        for sev in ["High", "Medium", "Low", "Info"] {
            let answer = json!({
                "defeated": true,
                "attack": "minor edge",
                "residualSeverity": sev
            });
            craft_step::validate::check(&schema, Some(&answer)).unwrap();
        }
        for bad in [
            json!({"defeated": true, "attack": "a", "residualSeverity": "Critical"}),
            json!({"defeated": true, "attack": "a", "residualSeverity": "low"}),
            json!({"defeated": true, "attack": "a", "residualSeverity": "Low", "extra": 1}),
        ] {
            assert!(
                craft_step::validate::check(&schema, Some(&bad)).is_err(),
                "expected schema rejection for {bad}"
            );
        }
    }

    #[test]
    fn red_team_applies_monotonic_residual_severity_downgrade_and_stops_blocking() {
        let mut state = state_with(resolved_high());

        let notes = take(
            &mut state.chain,
            &[attack_task(
                0,
                json!({"defeated": true, "attack": "minor edge slips through", "residualSeverity": "Low"}),
            )],
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains("— 1 overturned (still open)")),
            "{notes:?}"
        );
        let p = &state.chain.priors[0];
        assert_eq!(p.fate, Fate::StillOpen);
        assert_eq!(p.row.severity, "Low");
        assert_eq!(
            p.row.why,
            "core defect — fix incomplete: (red-team, severity lowered from High to Low) minor edge slips through"
        );
        assert_eq!(base_why(&p.row.why), "core defect");
        assert!(
            sanitize(&p.row.why).contains("(red-team, severity lowered from High to Low)"),
            "{}",
            p.row.why
        );
        assert_eq!(report::verdict(&state), "Approve");
        assert_eq!(ledger(&state.chain, &[])[0].severity, "Low");
    }

    #[test]
    fn red_team_ignores_escalation_same_severity_non_defeat_and_empty_attack() {
        // Same severity keeps original severity and plain (red-team) tag.
        let mut c = resolved_high();
        take(
            &mut c,
            &[attack_task(
                0,
                json!({"defeated": true, "attack": "still broken", "residualSeverity": "High"}),
            )],
        );
        assert_eq!(c.priors[0].fate, Fate::StillOpen);
        assert_eq!(c.priors[0].row.severity, "High");
        assert_eq!(
            c.priors[0].row.why,
            "core defect — fix incomplete: (red-team) still broken"
        );

        // Escalation attempt (bypassing schema check, e.g. from older state) cannot escalate.
        let mut c = resolved_high();
        let mut escal = Task::new(
            "red-team-0".into(),
            "rt".into(),
            "p".into(),
            Model::Opus,
            content::schema("attack").unwrap(),
            TaskKind::RedTeam { prior: 0 },
        );
        escal.state = TaskState::Answered;
        escal.answer = Some(
            json!({"defeated": true, "attack": "still broken", "residualSeverity": "Critical"}),
        );
        take(&mut c, &[escal]);
        assert_eq!(c.priors[0].row.severity, "High");
        assert_eq!(
            c.priors[0].row.why,
            "core defect — fix incomplete: (red-team) still broken"
        );

        // defeated=false leaves resolved and ignores residualSeverity.
        let mut c = resolved_high();
        take(
            &mut c,
            &[attack_task(
                0,
                json!({"defeated": false, "attack": "", "residualSeverity": "Low"}),
            )],
        );
        assert_eq!(c.priors[0].fate, Fate::Resolved);
        assert_eq!(c.priors[0].row.severity, "High");

        // defeated=true with empty attack discards invalid verdict and ignores residualSeverity.
        let mut c = resolved_high();
        take(
            &mut c,
            &[attack_task(
                0,
                json!({"defeated": true, "attack": "", "residualSeverity": "Low"}),
            )],
        );
        assert_eq!(c.priors[0].fate, Fate::Resolved);
        assert_eq!(c.priors[0].row.severity, "High");
    }

    #[test]
    fn adjudicator_downgrade_of_high_emits_red_team_with_original_severity() {
        let ctx = PromptContext::fixture("/r", "abc");
        let chain = chain_with(vec![
            high_prior(Fate::Pending, "High", None),
            high_prior(Fate::Pending, "Critical", None),
            high_prior(Fate::Pending, "Medium", None),
            high_prior(Fate::Pending, "High", None),
            high_prior(Fate::Pending, "High", None),
            high_prior(Fate::Pending, "High", None),
        ]);
        let ans = |status: &str, inv: &str, attack: &str, residual: Option<&str>| {
            let mut v = json!({
                "status": status, "currentLine": 5, "note": "n", "invariant": inv, "attack": attack
            });
            if let Some(sev) = residual {
                v["residualSeverity"] = json!(sev);
            }
            v
        };
        let adj = vec![
            // High -> Low: must dispatch red-team with original High severity.
            adj_task(0, ans("still-open", "inv-0", "minor edge", Some("Low"))),
            // Critical -> High: must dispatch red-team with original Critical severity.
            adj_task(1, ans("still-open", "inv-1", "still high", Some("High"))),
            // Medium -> Low was never Critical/High: must NOT dispatch red-team.
            adj_task(2, ans("still-open", "inv-2", "minor", Some("Low"))),
            // High still-open without residualSeverity (with or without attack): must NOT dispatch.
            adj_task(3, ans("still-open", "inv-3", "still broken", None)),
            adj_task(4, ans("still-open", "inv-4", "", None)),
            // High resolved WITH non-empty attack and no residualSeverity: must NOT dispatch.
            adj_task(5, ans("resolved", "inv-5", "still broken", None)),
        ];
        let rt = tasks(&ctx, &chain, &adj, Model::Opus).unwrap();
        assert_eq!(rt.len(), 2);
        assert_eq!(rt[0].kind, TaskKind::RedTeam { prior: 0 });
        assert!(
            rt[0].prompt.contains("FINDING: [High] bug"),
            "{}",
            rt[0].prompt
        );
        assert!(
            rt[0].prompt.contains("INVARIANT it violated: inv-0"),
            "{}",
            rt[0].prompt
        );
        assert_eq!(rt[1].kind, TaskKind::RedTeam { prior: 1 });
        assert!(
            rt[1].prompt.contains("FINDING: [Critical] bug"),
            "{}",
            rt[1].prompt
        );
        assert!(
            rt[1].prompt.contains("INVARIANT it violated: inv-1"),
            "{}",
            rt[1].prompt
        );

        // Even if called after judge() has already mutated p.row.severity to "Low"/"High",
        // tasks() uses downgraded_from to show original "[High]"/"[Critical]" in the prompt.
        let mut after_judge = chain;
        judge(&mut after_judge, &adj);
        assert_eq!(after_judge.priors[0].row.severity, "Low");
        assert_eq!(
            after_judge.priors[0].downgraded_from.as_deref(),
            Some("High")
        );
        assert_eq!(after_judge.priors[1].row.severity, "High");
        assert_eq!(
            after_judge.priors[1].downgraded_from.as_deref(),
            Some("Critical")
        );
        let rt2 = tasks(&ctx, &after_judge, &adj, Model::Opus).unwrap();
        assert_eq!(rt2.len(), 2);
        assert!(
            rt2[0].prompt.contains("FINDING: [High] bug"),
            "{}",
            rt2[0].prompt
        );
        assert!(
            rt2[1].prompt.contains("FINDING: [Critical] bug"),
            "{}",
            rt2[1].prompt
        );
    }

    #[test]
    fn critical_downgraded_to_high_runs_red_team_and_honors_verdict() {
        let ctx = PromptContext::fixture("/r", "abc");
        let adj_ans = json!({
            "status": "still-open",
            "currentLine": 5,
            "note": "core fixed",
            "invariant": "inv-crit",
            "attack": "residual edge",
            "residualSeverity": "High"
        });

        // defeated=true without residualSeverity restores Critical.
        let mut c = chain_with(vec![high_prior(Fate::Pending, "Critical", None)]);
        let adj = [adj_task(0, adj_ans.clone())];
        let rt = tasks(&ctx, &c, &adj, Model::Opus).unwrap();
        assert_eq!(rt.len(), 1);
        assert!(rt[0].prompt.contains("FINDING: [Critical] bug"));
        judge(&mut c, &adj);
        assert_eq!(c.priors[0].row.severity, "High");
        assert_eq!(c.priors[0].downgraded_from.as_deref(), Some("Critical"));
        let notes = take(
            &mut c,
            &[attack_task(
                0,
                json!({"defeated": true, "attack": "critical path still exploitable"}),
            )],
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains("1 downgraded Critical/High prior(s) attacked — 1 overturned")),
            "{notes:?}"
        );
        assert_eq!(c.priors[0].row.severity, "Critical");
        assert_eq!(c.priors[0].downgraded_from, None);
        assert_eq!(c.reopened, [0]);

        // defeated=false keeps High and clears downgraded_from.
        let mut c = chain_with(vec![high_prior(Fate::Pending, "Critical", None)]);
        judge(&mut c, &[adj_task(0, adj_ans)]);
        take(
            &mut c,
            &[attack_task(0, json!({"defeated": false, "attack": ""}))],
        );
        assert_eq!(c.priors[0].row.severity, "High");
        assert_eq!(c.priors[0].downgraded_from, None);
        assert!(c.reopened.is_empty());
    }

    #[test]
    fn critical_downgraded_to_low_runs_red_team_and_honors_verdict() {
        let adj_ans = json!({
            "status": "still-open",
            "currentLine": 5,
            "note": "core fixed",
            "invariant": "inv-crit",
            "attack": "residual edge",
            "residualSeverity": "Low"
        });

        // defeated=true with residualSeverity="High" raises Critical->Low up to High.
        let mut c = chain_with(vec![high_prior(Fate::Pending, "Critical", None)]);
        let adj = [adj_task(0, adj_ans.clone())];
        let ctx = PromptContext::fixture("/r", "abc");
        let rt = tasks(&ctx, &c, &adj, Model::Opus).unwrap();
        assert_eq!(rt.len(), 1);
        assert_eq!(rt[0].kind, TaskKind::RedTeam { prior: 0 });
        assert!(rt[0].prompt.contains("FINDING: [Critical] bug"));
        judge(&mut c, &adj);
        assert_eq!(c.priors[0].downgraded_from.as_deref(), Some("Critical"));
        assert_eq!(c.gating()[0]["severity"], json!("Critical"));
        take(
            &mut c,
            &[attack_task(
                0,
                json!({"defeated": true, "attack": "still high impact", "residualSeverity": "High"}),
            )],
        );
        assert_eq!(c.priors[0].row.severity, "High");
        assert_eq!(c.priors[0].downgraded_from, None);
        assert_eq!(c.reopened, [0]);

        // defeated=false keeps Low and clears Block.
        let mut state = state_with(chain_with(vec![high_prior(
            Fate::Pending,
            "Critical",
            None,
        )]));
        judge(&mut state.chain, &[adj_task(0, adj_ans)]);
        assert_eq!(report::verdict(&state), "Block");
        take(
            &mut state.chain,
            &[attack_task(0, json!({"defeated": false, "attack": ""}))],
        );
        assert_eq!(state.chain.priors[0].row.severity, "Low");
        assert_eq!(state.chain.priors[0].downgraded_from, None);
        assert_eq!(report::verdict(&state), "Approve");
    }

    #[test]
    fn red_team_on_downgraded_high_preserves_state_roundtrip_and_accepts_non_defeat() {
        let mut state = state_with(chain_with(vec![high_prior(Fate::Pending, "High", None)]));
        judge(
            &mut state.chain,
            &[adj_task(
                0,
                json!({
                    "status": "still-open",
                    "currentLine": 5,
                    "note": "core fixed",
                    "invariant": "inv",
                    "attack": "minor edge",
                    "residualSeverity": "Low"
                }),
            )],
        );
        state.phase = Phase::RedTeam;
        // Round-trip through state.json between Adjudicate and RedTeam.
        let tmp = tempfile::tempdir().unwrap();
        crate::state::save(tmp.path(), &state).unwrap();
        let mut resumed = crate::state::load(tmp.path()).unwrap();
        assert_eq!(
            resumed.chain.priors[0].downgraded_from.as_deref(),
            Some("High")
        );
        assert_eq!(report::verdict(&resumed), "Block");
        let notes = take(
            &mut resumed.chain,
            &[attack_task(0, json!({"defeated": false, "attack": ""}))],
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains("1 downgraded Critical/High prior(s) attacked — 0 overturned")),
            "{notes:?}"
        );
        assert_eq!(resumed.chain.priors[0].row.severity, "Low");
        assert_eq!(resumed.chain.priors[0].downgraded_from, None);
        assert!(resumed.chain.reopened.is_empty());
        assert_eq!(report::verdict(&resumed), "Approve");
        // downgradedFrom never leaks into LedgerRow.
        let led = serde_json::to_value(ledger(&resumed.chain, &[])).unwrap();
        assert!(led[0].get("downgradedFrom").is_none(), "{led}");
    }

    #[test]
    fn red_team_on_downgraded_high_restores_or_raises_without_escalating() {
        // 1. defeated=true with no residualSeverity: restored to High (Block).
        let mut state = state_with(chain_with(vec![high_prior(
            Fate::StillOpen,
            "Low",
            Some("High"),
        )]));
        state.chain.priors[0].row.why =
            "core defect — fix incomplete (severity lowered from High to Low): minor edge".into();
        let notes = take(
            &mut state.chain,
            &[attack_task(
                0,
                json!({"defeated": true, "attack": "core bug still hits"}),
            )],
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains("1 downgraded Critical/High prior(s) attacked — 1 overturned")),
            "{notes:?}"
        );
        assert_eq!(state.chain.priors[0].row.severity, "High");
        assert_eq!(state.chain.priors[0].downgraded_from, None);
        assert_eq!(
            state.chain.priors[0].row.why,
            "core defect — fix incomplete: (red-team) core bug still hits"
        );
        assert_eq!(base_why(&state.chain.priors[0].row.why), "core defect");
        assert_eq!(state.chain.reopened, [0]);
        assert_eq!(report::verdict(&state), "Block");

        // 2. defeated=true with residualSeverity="Medium" on High->Low: raised to Medium (Warning).
        let mut state = state_with(chain_with(vec![high_prior(
            Fate::StillOpen,
            "Low",
            Some("High"),
        )]));
        take(
            &mut state.chain,
            &[attack_task(
                0,
                json!({"defeated": true, "attack": "medium impact edge", "residualSeverity": "Medium"}),
            )],
        );
        assert_eq!(state.chain.priors[0].row.severity, "Medium");
        assert_eq!(
            state.chain.priors[0].row.why,
            "core defect — fix incomplete: (red-team, severity lowered from High to Medium) medium impact edge"
        );
        assert_eq!(state.chain.reopened, [0]);
        assert_eq!(report::verdict(&state), "Warning");
    }

    #[test]
    fn red_team_on_regressed_downgraded_high_restores_without_escalating() {
        let mut state = state_with(chain_with(vec![high_prior(
            Fate::Regressed,
            "Low",
            Some("High"),
        )]));
        take(
            &mut state.chain,
            &[attack_task(
                0,
                json!({"defeated": true, "attack": "regressed badly", "residualSeverity": "High"}),
            )],
        );
        assert_eq!(state.chain.priors[0].fate, Fate::Regressed);
        assert_eq!(state.chain.priors[0].row.severity, "High");
        assert_eq!(
            state.chain.priors[0].row.why,
            "core defect — REGRESSED after fix: (red-team) regressed badly"
        );
        assert_eq!(report::verdict(&state), "Block");
    }

    #[test]
    fn red_team_on_downgraded_high_preserves_adjudicator_on_weaker_attack() {
        // Zero red-team tasks produces no summary note.
        assert!(take(&mut resolved_high(), &[]).is_empty());

        // defeated=true with residualSeverity <= adjudicator severity: adjudicator's stands.
        for (adj, rt) in [("Medium", "Low"), ("Low", "Low")] {
            let mut c = chain_with(vec![high_prior(Fate::StillOpen, adj, Some("High"))]);
            c.priors[0].row.why = format!(
                "core defect — fix incomplete (severity lowered from High to {adj}): adj attack"
            );
            let orig_why = c.priors[0].row.why.clone();
            let notes = take(
                &mut c,
                &[attack_task(
                    0,
                    json!({"defeated": true, "attack": "weaker", "residualSeverity": rt}),
                )],
            );
            assert_eq!(c.priors[0].row.severity, adj);
            assert_eq!(c.priors[0].row.why, orig_why);
            assert!(c.reopened.is_empty());
            assert!(
                notes.iter().any(|n| n.contains("— 0 overturned")),
                "{notes:?}"
            );
        }
    }

    #[test]
    fn dead_or_invalid_red_team_reverts_downgrade_and_preserves_original_in_ledger_and_gating() {
        let downgraded = |lowered: &str, orig: &str| {
            let mut p = high_prior(Fate::StillOpen, lowered, Some(orig));
            p.row.why = format!(
                "core defect — fix incomplete (severity lowered from {orig} to {lowered}): minor"
            );
            p
        };
        let mut malformed = Task::new(
            "red-team-3".into(),
            "rt".into(),
            "p".into(),
            Model::Opus,
            content::schema("attack").unwrap(),
            TaskKind::RedTeam { prior: 3 },
        );
        malformed.state = TaskState::Answered;
        malformed.answer = Some(json!({"attack": "missing defeated flag"}));

        let mut c = chain_with(vec![
            high_prior(Fate::Resolved, "High", None),
            downgraded("Low", "High"),
            downgraded("Low", "Critical"),
            downgraded("Medium", "High"),
            high_prior(Fate::StillOpen, "Low", Some("Medium")),
        ]);
        let notes = take(
            &mut c,
            &[
                attack_task(0, json!({"defeated": false, "attack": ""})),
                dead_attack_task(1),
                attack_task(2, json!({"defeated": true, "attack": ""})),
                malformed,
                attack_task(4, json!({"defeated": true, "attack": "ignored"})),
            ],
        );
        assert!(
            notes.iter().any(|n| n
                .contains("unverified severity downgrade from High to Low reverted; keeping High")),
            "{notes:?}"
        );
        assert!(
            notes.iter().any(|n| n.contains(
                "unverified severity downgrade from Critical to Low reverted, keeping Critical"
            )),
            "{notes:?}"
        );
        assert!(
            notes.iter().any(|n| n.contains(
                "4 resolved/downgraded Critical/High prior(s) attacked — 0 overturned, 1 red team(s) died, 2 invalid"
            )),
            "{notes:?}"
        );

        // Dead/invalid/malformed red-team restores the original severity and keeps the attack.
        let reverted = [
            (1, "High", "its red team died"),
            (2, "Critical", "its red team's answer was invalid"),
            (3, "High", "its red team's answer was invalid"),
        ];
        let why = |cause: &str| {
            format!("core defect — fix incomplete (severity lowering UNVERIFIED: {cause}): minor")
        };
        for (idx, expected, cause) in reverted {
            assert_eq!(c.priors[idx].downgraded_from, None);
            assert_eq!(c.priors[idx].row.severity, expected);
            assert_eq!(c.priors[idx].row.why, why(cause));
        }
        assert_eq!(c.priors[4].row.severity, "Low");

        // Chain::gating(), INCOMPLETE round.json (interrupted::finished_ledger), and finished
        // carry::ledger all preserve original Critical/High severities.
        let gating = c.gating();
        let gating_sevs: Vec<&str> = gating
            .iter()
            .filter_map(|f| f["severity"].as_str())
            .collect();
        assert_eq!(gating_sevs, ["High", "Critical", "High", "Medium"]);

        let inc_rows = crate::rereview::interrupted::finished_ledger(&c, &[], &[]);
        for (idx, expected, cause) in reverted {
            assert_eq!(inc_rows[idx].severity, expected);
            assert_eq!(inc_rows[idx].why, why(cause));
        }
        let fin_rows = ledger(&c, &[]);
        assert_eq!(
            [
                fin_rows[0].severity.as_str(),
                fin_rows[1].severity.as_str(),
                fin_rows[2].severity.as_str()
            ],
            ["High", "Critical", "High"]
        );
    }

    /// An adjudicator's answer of `status` with `attack`, lowering the severity to `residual`.
    fn judged_as(status: &str, attack: &str, residual: Option<&str>) -> serde_json::Value {
        let mut a = json!({
            "status": status, "currentLine": 5, "note": "", "invariant": "inv", "attack": attack
        });
        if let Some(r) = residual {
            a["residualSeverity"] = json!(r);
        }
        a
    }

    /// What is still broken outlives a red team that settled nothing, under the original severity
    /// and a mark no cheap "untouched" answer carries past; the next judgement of the code cuts it.
    #[test]
    fn an_unverified_lowering_keeps_the_attack_and_its_mark_until_the_next_judgement() {
        let mut no_verdict = attack_task(0, json!({"defeated": false, "attack": ""}));
        no_verdict.answer = Some(json!({"attack": "a verdict is missing"}));
        let no_attack = attack_task(0, json!({"defeated": true, "attack": ""}));
        let invalid = "its red team's answer was invalid";
        for (status, fate, marker) in [
            ("still-open", Fate::StillOpen, "fix incomplete"),
            ("regressed", Fate::Regressed, "REGRESSED after fix"),
        ] {
            for (task, cause, said) in [
                (dead_attack_task(0), "its red team died", "died — "),
                (no_attack.clone(), invalid, "claimed defeat with NO attack"),
                (no_verdict.clone(), invalid, "did not say whether"),
            ] {
                let mut c = chain_with(vec![high_prior(Fate::Pending, "High", None)]);
                judge(
                    &mut c,
                    &[adj_task(0, judged_as(status, "empty input", Some("Low")))],
                );
                let notes = take(&mut c, &[task]);
                assert!(notes[0].contains(said), "{notes:?}");
                assert_eq!(
                    notes[0].contains("claimed defeat"),
                    said.contains("claimed defeat"),
                    "{notes:?}"
                );
                let p = c.priors[0].clone();
                assert_eq!((p.fate, p.row.severity.as_str()), (fate, "High"));
                assert_eq!(p.downgraded_from, None);
                assert_eq!(
                    p.row.why,
                    format!(
                        "core defect — {marker} (severity lowering UNVERIFIED: {cause}): empty input"
                    )
                );
                let row = ledger(&c, &[]).remove(0);
                assert_eq!(row.why, p.row.why, "the ledger keeps the mark");
                assert!(unsettled(&row.why), "{}", row.why);
                assert_eq!(base_why(&row.why), "core defect");

                // The next round's judgement, of a prior as that ledger hands it over.
                let next = |answer: serde_json::Value| {
                    let mut c = chain_with(vec![PriorFinding {
                        row: row.clone(),
                        ..high_prior(Fate::Pending, "High", None)
                    }]);
                    judge(&mut c, &[adj_task(0, answer)]);
                    c
                };
                let c = next(judged_as("still-open", "", None));
                assert_eq!(
                    c.priors[0].row.why,
                    format!("core defect — {marker}: empty input"),
                    "judged: the attack stays, the mark goes"
                );
                let c = next(judged_as("regressed", "null input", None));
                assert_eq!(
                    c.priors[0].row.why,
                    "core defect — REGRESSED after fix: null input"
                );
                // Lowered again, its red team dead again: one mark, not two.
                let mut c = next(judged_as(status, "null input", Some("Low")));
                take(&mut c, &[dead_attack_task(0)]);
                assert_eq!(
                    c.priors[0].row.why,
                    format!(
                        "core defect — {marker} (severity lowering UNVERIFIED: its red team died): null input"
                    )
                );
            }
        }
    }

    /// A judge that lowers the severity and names no attack leaves what an earlier round found
    /// still broken, so a red team that settles nothing has it to give back.
    #[test]
    fn a_lowering_with_no_attack_keeps_the_one_recorded_before_it() {
        for (before, kept) in [
            ("core defect", "core defect — fix incomplete@"),
            (
                "core defect — fix incomplete: empty (null) input",
                "core defect — fix incomplete@: empty (null) input",
            ),
            (
                "core defect — REGRESSED after fix (severity lowering UNVERIFIED: its red team died): x",
                "core defect — REGRESSED after fix@: x",
            ),
            (
                "core defect — fix incomplete (severity lowered from Critical to High): x",
                "core defect — fix incomplete@: x",
            ),
            (
                "core defect — UNVERIFIED (adjudicator could not tell): n",
                "core defect — fix incomplete@",
            ),
        ] {
            let mut c = chain_with(vec![high_prior(Fate::Pending, "High", None)]);
            c.priors[0].row.why = before.into();
            judge(
                &mut c,
                &[adj_task(0, judged_as("still-open", "", Some("Low")))],
            );
            assert_eq!(
                c.priors[0].row.why,
                kept.replace('@', " (severity lowered from High to Low)")
            );
            take(&mut c, &[dead_attack_task(0)]);
            assert_eq!(
                c.priors[0].row.why,
                kept.replace('@', " (severity lowering UNVERIFIED: its red team died)")
            );
        }
    }

    /// So does a judge that calls the prior regressed and says nothing of how: what an earlier round
    /// found still broken stands; its own attack or note takes that place.
    #[test]
    fn a_regressed_answer_with_nothing_said_keeps_the_attack_recorded_before_it() {
        for (before, kept) in [
            (
                "core defect — fix incomplete: empty (null) input",
                "empty (null) input",
            ),
            (
                "core defect — REGRESSED after fix (severity lowering UNVERIFIED: its red team died): x",
                "x",
            ),
            ("core defect", ""),
        ] {
            for (attack, note, what) in [("", "", kept), ("a", "n", "a"), ("", "n", "n")] {
                let judged = |residual: Option<&str>| {
                    let mut c = chain_with(vec![high_prior(Fate::Pending, "High", None)]);
                    c.priors[0].row.why = before.into();
                    let mut answer = judged_as("regressed", attack, residual);
                    answer["note"] = json!(note);
                    judge(&mut c, &[adj_task(0, answer)]);
                    c
                };
                let c = judged(None);
                assert_eq!(
                    c.priors[0].row.why,
                    format!("core defect — REGRESSED after fix: {what}")
                );
                let mut c = judged(Some("Low"));
                assert_eq!(
                    c.priors[0].row.why,
                    format!(
                        "core defect — REGRESSED after fix (severity lowered from High to Low): {what}"
                    )
                );
                take(&mut c, &[dead_attack_task(0)]);
                assert_eq!(
                    c.priors[0].row.why,
                    format!(
                        "core defect — REGRESSED after fix (severity lowering UNVERIFIED: its red team died): {what}"
                    )
                );
            }
        }
    }
}
