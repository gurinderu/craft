//! The red team on a prior Critical or High finding its adjudicator called resolved, as the
//! adjudicate track of `integrations/shared/review-adjudicate-priors.mjs` sends it (`shouldRedTeam`,
//! `classifyRedTeam` in `integrations/shared/review-adjudicate.mjs`): an independent agent that never sees the
//! adjudicator's verdict attacks the fix under the invariant it named. A concrete attack reopens
//! the finding; a dead red team, or one claiming defeat with no attack, leaves it resolved on the
//! adjudicator's own attack pass, and says so.

use craft_store::js::JsStr;
use serde_json::Value;

use super::judge::{field, residual_downgrade};
use super::{Chain, Fate};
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

/// One red team per Critical or High prior whose adjudicator among `tasks` answered a clean
/// `resolved` — no attack of its own — on `model`, the plan's lens model as the engine asks it
/// (`adjudModel`). Built before the answers move the priors, so each names the line and rationale
/// its adjudicator was asked about.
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
        let clean =
            field(a, "status") == "resolved" && prompts::sanitize(field(a, "attack")).is_empty();
        if !clean || !high(&p.row.severity) {
            continue;
        }
        out.push(Task::new(
            format!("red-team-{prior}"),
            format!(
                "redteam:{}:{}",
                crate::plain::visible(&p.row.file),
                p.row.line
            ),
            prompts::red_team_prompt(ctx, &p.row, field(a, "invariant"))?,
            model,
            content::schema("attack")?,
            TaskKind::RedTeam { prior },
        ));
    }
    Ok(out)
}

/// Takes the red teams' answers among `tasks` into the chain's priors: a concrete attack reopens
/// its prior still open. Returns the notes of what the red teams did.
pub fn take(chain: &mut Chain, tasks: &[Task]) -> Vec<String> {
    let mut notes = Vec::new();
    let [mut overturned, mut died, mut invalid] = [0; 3];
    let mut reopened = Vec::new();
    for t in tasks {
        let TaskKind::RedTeam { prior } = t.kind else {
            continue;
        };
        let Some(p) = chain
            .priors
            .get_mut(prior)
            .filter(|p| p.fate == Fate::Resolved)
        else {
            continue;
        };
        let at = format!("{}:{}", p.row.file, p.row.line);
        let Some(a) = answered(t) else {
            died += 1;
            notes.push(format!("the red team for {at} died — \"resolved\" stands on the adjudicator's own attack pass only"));
            continue;
        };
        if a.get("defeated") != Some(&Value::Bool(true)) {
            continue;
        }
        let attack = prompts::sanitize(field(a, "attack"));
        if attack.is_empty() {
            invalid += 1;
            notes.push(format!("the red team for {at} claimed defeat with NO attack — invalid verdict discarded, keeping resolved"));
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
    let ran = tasks
        .iter()
        .filter(|t| matches!(t.kind, TaskKind::RedTeam { .. }))
        .count();
    if ran > 0 {
        notes.push(format!("red team: {ran} resolved Critical/High prior(s) attacked — {overturned} overturned (still open), {died} red team(s) died, {invalid} invalid"));
    }
    notes
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::take;
    use crate::absorbed::base_why;
    use crate::agent::Model;
    use crate::ledger::LedgerRow;
    use crate::prompts::sanitize;
    use crate::report;
    use crate::rereview::{Chain, Fate, PriorFinding, PriorRun, ledger};
    use crate::state::{RunState, Task, TaskKind, TaskState};

    fn resolved_high() -> Chain {
        Chain {
            round: 2,
            prior: Some(PriorRun {
                dir: "/r1".into(),
                round: 1,
                head: "abc".into(),
                ..PriorRun::default()
            }),
            priors: vec![PriorFinding {
                row: LedgerRow {
                    file: "src/lib.rs".into(),
                    line: 5,
                    severity: "High".into(),
                    tier: "confirmed".into(),
                    disposition: "open".into(),
                    rule_id: "R1".into(),
                    title: "bug".into(),
                    why: "core defect".into(),
                    rounds_open: 1,
                    ..LedgerRow::default()
                },
                fate: Fate::Resolved,
                located: true,
                contradicts: None,
            }],
            ..Chain::default()
        }
    }

    fn attack_task(prior: usize, answer: serde_json::Value) -> Task {
        let mut t = Task::new(
            format!("red-team-{prior}"),
            "rt".into(),
            "p".into(),
            Model::Opus,
            json!({}),
            TaskKind::RedTeam { prior },
        );
        t.state = TaskState::Answered;
        t.answer = Some(answer);
        t
    }

    #[test]
    fn red_team_applies_monotonic_residual_severity_downgrade_and_stops_blocking() {
        let mut state: RunState = serde_json::from_value(json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "rescan"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        state.chain = resolved_high();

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
        // Escalation and same severity keep original severity and plain (red-team) tag.
        for sev in ["Critical", "High"] {
            let mut c = resolved_high();
            take(
                &mut c,
                &[attack_task(
                    0,
                    json!({"defeated": true, "attack": "still broken", "residualSeverity": sev}),
                )],
            );
            assert_eq!(c.priors[0].fate, Fate::StillOpen);
            assert_eq!(c.priors[0].row.severity, "High");
            assert_eq!(
                c.priors[0].row.why,
                "core defect — fix incomplete: (red-team) still broken"
            );
        }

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
}
