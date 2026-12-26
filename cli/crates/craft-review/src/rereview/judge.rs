//! The prior round's open findings adjudicated, as `adjudicateOne` in `integrations/shared/review-adjudicate.mjs`
//! judges each answer.

use craft_kernel::verdict::Severity;
use serde_json::Value;

use super::{Chain, Fate, carry_check, touched};
use crate::absorbed::{DEFERRAL_RELEASED, RESOLVED, base_why, without_resolved};
use crate::agent::Model;
use crate::content::{self, ContentError};
use crate::coverage;
use crate::ledger::LedgerRow;
use crate::profile::Profile;
use crate::prompts::{self, PromptContext};
use crate::state::{Task, TaskKind, TaskState};

/// The skill whose rubric judges a finding in `file` raised by the lens `source`: that lens's own
/// rubric or its profile's, the general rules otherwise — a runbook's too, so its steps need not be
/// read again.
fn rubric_for(file: &str, source: &str, profiles: &[Profile]) -> String {
    coverage::assign(&[file.to_owned()], profiles, &|_| false)
        .first()
        .and_then(|(i, _)| profiles.get(*i))
        .map_or_else(|| "review-rules".into(), |p| p.rubric_of(source).to_owned())
}

/// One carry-check per prior finding its author set aside, and one adjudicator per prior finding
/// still open and checked, on the lens model; none when nothing changed since the prior round.
///
/// # Errors
/// When a prompt cannot be rendered or the schema read.
pub fn tasks(
    ctx: &PromptContext,
    chain: &Chain,
    profiles: &[Profile],
) -> Result<Vec<Task>, ContentError> {
    // Nothing changed since the prior round: nothing to judge again (realm @nick/craft, node #1054).
    if chain.unchanged.is_some() {
        return Ok(Vec::new());
    }
    let mut out = carry_check::tasks(ctx, chain)?;
    for (i, p) in chain.priors.iter().enumerate() {
        if p.fate != Fate::Pending {
            continue;
        }
        let rubric = rubric_for(&p.row.file, &p.row.source, profiles);
        out.push(Task::new(
            format!("adjudicate-{i}"),
            format!(
                "adjudicate:{}:{}",
                crate::plain::visible(&p.row.file),
                p.row.line
            ),
            prompts::adjudicate_prompt(ctx, &p.row, &rubric)?,
            Model::Opus,
            content::schema("adjudicate")?,
            TaskKind::Adjudicate { prior: i },
        ));
    }
    Ok(out)
}

pub(super) fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// Strictly monotonic downgrade from `current` severity to the optional `residualSeverity` in
/// `answer`: returns `Some((old, new))` only when both parse as canonical [`Severity`] values and
/// `new < old`. Escalations (`new >= old`), unknown values, and missing fields return `None`.
pub(super) fn residual_downgrade(current: &str, answer: &Value) -> Option<(Severity, Severity)> {
    let new = Severity::parse(field(answer, "residualSeverity"))?;
    let old = Severity::parse(current)?;
    (new < old).then_some((old, new))
}

/// Whether an adjudicator `answer` applies a `residualSeverity` downgrade that drops a
/// `Critical` or `High` prior below `High` (disarming a blocker and requiring independent
/// red-team verification).
pub(super) fn disarmed_high(current: &str, answer: &Value) -> Option<(Severity, Severity)> {
    let attack = prompts::sanitize(field(answer, "attack"));
    let applies = match field(answer, "status") {
        "resolved" if attack.is_empty() => false,
        "cannot-tell" => false,
        _ => true,
    };
    if !applies {
        return None;
    }
    residual_downgrade(current, answer)
        .filter(|&(old, new)| old >= Severity::High && new < Severity::High)
}

/// The fate of a prior from its adjudicator's answer, `None` when it gave none, its rationale,
/// and any strictly monotonic residual severity downgrade.
fn fate_of(row: &LedgerRow, answer: Option<&Value>) -> (Fate, String, Option<Severity>) {
    let base = base_why(&row.why);
    let Some(a) = answer else {
        let why =
            format!("{base} — still-open (adjudicator did not run; kept still-open by default)");
        return (Fate::StillOpen, why, None);
    };
    let attack = prompts::sanitize(field(a, "attack"));
    let note = prompts::sanitize(field(a, "note"));
    match field(a, "status") {
        "resolved" if attack.is_empty() && note.is_empty() => {
            (Fate::Resolved, without_resolved(&row.why).to_owned(), None)
        }
        // The adjudicator's note — why it holds the defect gone — rides the rationale into the
        // report and the tombstone (realm @nick/craft, node #982).
        "resolved" if attack.is_empty() => {
            (Fate::Resolved, format!("{base}{RESOLVED}{note}"), None)
        }
        "cannot-tell" => (
            Fate::StillOpen,
            format!("{base} — UNVERIFIED (adjudicator could not tell): {note}"),
            None,
        ),
        "regressed" => {
            let what = if attack.is_empty() { note } else { attack };
            let downgrade = residual_downgrade(&row.severity, a);
            let why = match downgrade {
                Some((old, new)) => format!(
                    "{base} — REGRESSED after fix (severity lowered from {} to {}): {what}",
                    old.as_str(),
                    new.as_str()
                ),
                None => format!("{base} — REGRESSED after fix: {what}"),
            };
            (Fate::Regressed, why, downgrade.map(|(_, new)| new))
        }
        // still-open, a resolved that carries an attack, and any status the schema does not know.
        _ => {
            let downgrade = residual_downgrade(&row.severity, a);
            let why = match (attack.is_empty(), downgrade) {
                (true, None) => without_resolved(&row.why).to_owned(),
                (true, Some((old, new))) => format!(
                    "{base} — fix incomplete (severity lowered from {} to {})",
                    old.as_str(),
                    new.as_str()
                ),
                (false, None) => format!("{base} — fix incomplete: {attack}"),
                (false, Some((old, new))) => format!(
                    "{base} — fix incomplete (severity lowered from {} to {}): {attack}",
                    old.as_str(),
                    new.as_str()
                ),
            };
            (Fate::StillOpen, why, downgrade.map(|(_, new)| new))
        }
    }
}

/// Settles each prior carried as Known and deferred (`deferralHeld` in
/// `integrations/shared/review-adjudicate-priors.mjs`; realm @nick/craft, node #204) once the memory is recalled:
/// one whose question still `holds` stays deferred, out of the verdict; one a record releases counts
/// again, kept still open until the next round adjudicates it. A deferred prior whose code changed
/// since its question's anchor was never carried: it is adjudicated and counted by its answer.
/// Returns the notes of the released.
pub fn hold_deferrals(chain: &mut Chain, holds: &dyn Fn(&LedgerRow) -> bool) -> Vec<String> {
    let mut notes = Vec::new();
    for p in chain
        .priors
        .iter_mut()
        .filter(|p| p.fate == Fate::Deferred && !holds(&p.row))
    {
        // Released by a record that answers its question, it counts again; no adjudicator was
        // asked for it beside the scouts, so it is kept still open and adjudicated next round.
        p.row.why = format!("{}{DEFERRAL_RELEASED}", base_why(&p.row.why));
        p.row.disposition = "open".into();
        p.fate = Fate::StillOpen;
        notes.push(format!(
            "the deferral on {}:{} no longer holds — a record answers its question: kept still open, adjudicated next round",
            p.row.file, p.row.line
        ));
    }
    notes
}

/// Takes the adjudicators' answers among `tasks` into the chain's priors: each one's fate, its
/// re-located line and its rationale; a dead adjudicator keeps its prior still open, and so does
/// having none ([`touched::carry`]). Returns the notes of what could not be judged.
pub fn judge(chain: &mut Chain, tasks: &[Task]) -> Vec<String> {
    let mut notes = carry_check::judge(chain, tasks);
    notes.extend(touched::carry(chain, tasks));
    for t in tasks {
        let TaskKind::Adjudicate { prior } = t.kind else {
            continue;
        };
        let Some(p) = chain.priors.get_mut(prior) else {
            continue;
        };
        let answer = t.answer.as_ref().filter(|_| t.state == TaskState::Answered);
        if answer.is_none() {
            notes.push(format!(
                "the adjudicator of {}:{} gave no valid answer ({}): the prior finding is kept still open",
                p.row.file,
                p.row.line,
                t.error.as_deref().unwrap_or("no answer")
            ));
        }
        let (fate, why, downgrade) = fate_of(&p.row, answer);
        let line = answer
            .and_then(|a| a.get("currentLine"))
            .and_then(Value::as_i64)
            .filter(|l| *l > 0);
        if let Some(l) = line {
            p.row.line = l;
        }
        p.downgraded_from = None;
        if let Some(new) = downgrade {
            if let Some(old) = Severity::parse(&p.row.severity)
                && old >= Severity::High
                && new < Severity::High
            {
                p.downgraded_from = Some(old.as_str().to_owned());
            }
            new.as_str().clone_into(&mut p.row.severity);
        }
        p.fate = fate;
        // `currentLine` 0 is "not found": such a prior keeps the old line, and with it the
        // file-and-rule key.
        p.located = line.is_some();
        p.row.why = why;
    }
    notes
}

#[cfg(test)]
mod hold_tests;

#[cfg(test)]
mod resolved_tests;

#[cfg(test)]
mod rubric_tests {
    use super::rubric_for;
    use crate::profile::Profile;

    #[test]
    fn a_prior_is_judged_by_its_lens_rubric_then_its_files_profile() {
        let all = Profile::all().unwrap();
        assert_eq!(rubric_for("src/db.rs", "sql-queries", &all), "sql-review");
        assert_eq!(rubric_for("src/db.rs", "errors", &all), "rust-review");
        assert_eq!(rubric_for("db/1.sql", "sql-migrations", &all), "sql-review");
        assert_eq!(rubric_for("app/db.py", "sql-queries", &all), "sql-review");
        assert_eq!(rubric_for("README.md", "sql-queries", &all), "review-rules");
    }
}

#[cfg(test)]
mod residual_severity_tests {
    use craft_kernel::verdict::Severity;
    use serde_json::json;

    use super::{disarmed_high, fate_of, judge, residual_downgrade};
    use crate::absorbed::base_why;
    use crate::agent::Model;
    use crate::content;
    use crate::ledger::LedgerRow;
    use crate::prompts::sanitize;
    use crate::report;
    use crate::rereview::{Chain, Fate, PriorFinding, PriorRun, ledger, take_attacks};
    use crate::state::{RunState, Task, TaskKind, TaskState};

    fn high_row() -> LedgerRow {
        LedgerRow {
            file: "src/lib.rs".into(),
            line: 10,
            severity: "High".into(),
            tier: "confirmed".into(),
            disposition: "open".into(),
            rule_id: "R1".into(),
            title: "breaks invariant".into(),
            why: "core defect".into(),
            rounds_open: 1,
            ..LedgerRow::default()
        }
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

    fn base_state(priors: Vec<PriorFinding>) -> RunState {
        let mut state: RunState = serde_json::from_value(json!({
            "version": crate::state::STATE_VERSION,
            "context": {"repo": "/r", "base": "origin/main", "spec": "", "craftRoot": null, "craftVersion": null, "reReview": "rescan"},
            "diff": {"base": "origin/main", "mergeBase": "abc", "head": "def", "dirty": false, "files": [], "stat": "", "log": ""},
            "tracks": [], "light": false, "phase": "done", "tasks": [],
            "rounds": {"round": 1, "pool": [], "yields": [], "expected": [], "returned": [], "failures": {}},
            "findings": [], "settled": [], "notes": [], "notRun": []
        }))
        .unwrap();
        state.chain = Chain {
            round: 2,
            prior: Some(PriorRun {
                dir: "/r1".into(),
                round: 1,
                head: "abc".into(),
                ..PriorRun::default()
            }),
            priors,
            ..Chain::default()
        };
        state
    }

    #[test]
    fn adjudicate_schema_accepts_valid_residual_severity_and_rejects_invalid_values() {
        let schema = content::schema("adjudicate").unwrap();
        for sev in ["High", "Medium", "Low", "Info"] {
            let answer = json!({
                "status": "still-open",
                "currentLine": 12,
                "note": "core fixed",
                "invariant": "inv",
                "attack": "minor edge",
                "residualSeverity": sev
            });
            craft_step::validate::check(&schema, Some(&answer)).unwrap();
        }
        for bad in [
            json!({
                "status": "still-open",
                "currentLine": 12,
                "note": "n",
                "invariant": "inv",
                "attack": "a",
                "residualSeverity": "Critical"
            }),
            json!({
                "status": "still-open",
                "currentLine": 12,
                "note": "n",
                "invariant": "inv",
                "attack": "a",
                "residualSeverity": "low"
            }),
            json!({
                "status": "still-open",
                "currentLine": 12,
                "note": "n",
                "invariant": "inv",
                "attack": "a",
                "residualSeverity": "Low",
                "unexpected": true
            }),
        ] {
            assert!(
                craft_step::validate::check(&schema, Some(&bad)).is_err(),
                "expected schema rejection for {bad}"
            );
        }
    }

    #[test]
    fn residual_downgrade_is_strictly_monotonic() {
        assert_eq!(
            residual_downgrade("High", &json!({"residualSeverity": "Low"})),
            Some((Severity::High, Severity::Low))
        );
        assert_eq!(
            residual_downgrade("Critical", &json!({"residualSeverity": "Medium"})),
            Some((Severity::Critical, Severity::Medium))
        );
        assert_eq!(
            residual_downgrade("Medium", &json!({"residualSeverity": "Info"})),
            Some((Severity::Medium, Severity::Info))
        );
        // Same severity or escalation is ignored.
        assert_eq!(
            residual_downgrade("High", &json!({"residualSeverity": "High"})),
            None
        );
        assert_eq!(
            residual_downgrade("Medium", &json!({"residualSeverity": "High"})),
            None
        );
        assert_eq!(
            residual_downgrade("Low", &json!({"residualSeverity": "Critical"})),
            None
        );
        // Missing, invalid, or unknown current severity is ignored.
        assert_eq!(residual_downgrade("High", &json!({})), None);
        assert_eq!(
            residual_downgrade("High", &json!({"residualSeverity": "low"})),
            None
        );
        assert_eq!(
            residual_downgrade("Bogus", &json!({"residualSeverity": "Low"})),
            None
        );
    }

    #[test]
    fn disarmed_high_detects_only_blockers_dropped_below_high() {
        let ans = |status: &str, attack: &str, sev: &str| {
            json!({
                "status": status,
                "currentLine": 10,
                "note": "n",
                "invariant": "inv",
                "attack": attack,
                "residualSeverity": sev
            })
        };
        assert_eq!(
            disarmed_high("High", &ans("still-open", "edge", "Low")),
            Some((Severity::High, Severity::Low))
        );
        assert_eq!(
            disarmed_high("High", &ans("regressed", "edge", "Medium")),
            Some((Severity::High, Severity::Medium))
        );
        assert_eq!(
            disarmed_high("Critical", &ans("still-open", "", "Medium")),
            Some((Severity::Critical, Severity::Medium))
        );
        // Resolved with an attack falls into still-open and applies residualSeverity, so it counts.
        assert_eq!(
            disarmed_high("High", &ans("resolved", "edge", "Low")),
            Some((Severity::High, Severity::Low))
        );
        // Clean resolved and cannot-tell never apply residualSeverity.
        assert_eq!(disarmed_high("High", &ans("resolved", "", "Low")), None);
        assert_eq!(disarmed_high("High", &ans("cannot-tell", "", "Low")), None);
        // Critical -> High stays blocking (High), Medium -> Low was never Critical/High.
        assert_eq!(
            disarmed_high("Critical", &ans("still-open", "still bad", "High")),
            None
        );
        assert_eq!(
            disarmed_high("Medium", &ans("still-open", "edge", "Low")),
            None
        );
    }

    #[test]
    fn adjudicator_downgrades_only_on_still_open_and_regressed_and_keeps_base_why_clean() {
        let row = high_row();

        // Still-open with attack: downgraded, note inside suffix, base_why and sanitize clean.
        let (fate, why, down) = fate_of(
            &row,
            Some(&json!({
                "status": "still-open",
                "currentLine": 12,
                "note": "core fixed",
                "invariant": "inv",
                "attack": "minor edge",
                "residualSeverity": "Low"
            })),
        );
        assert_eq!((fate, down), (Fate::StillOpen, Some(Severity::Low)));
        assert_eq!(
            why,
            "core defect — fix incomplete (severity lowered from High to Low): minor edge"
        );
        assert_eq!(base_why(&why), "core defect");
        assert!(
            sanitize(&why).contains("(severity lowered from High to Low)"),
            "{why}"
        );

        // Still-open with empty attack: still records downgrade inside suffix.
        let (fate, why, down) = fate_of(
            &row,
            Some(&json!({
                "status": "still-open",
                "currentLine": 12,
                "note": "core fixed",
                "invariant": "inv",
                "attack": "",
                "residualSeverity": "Low"
            })),
        );
        assert_eq!((fate, down), (Fate::StillOpen, Some(Severity::Low)));
        assert_eq!(
            why,
            "core defect — fix incomplete (severity lowered from High to Low)"
        );
        assert_eq!(base_why(&why), "core defect");

        // Regressed: downgraded, note inside suffix, base_why clean.
        let (fate, why, down) = fate_of(
            &row,
            Some(&json!({
                "status": "regressed",
                "currentLine": 15,
                "note": "n",
                "invariant": "inv",
                "attack": "minor regression",
                "residualSeverity": "Medium"
            })),
        );
        assert_eq!((fate, down), (Fate::Regressed, Some(Severity::Medium)));
        assert_eq!(
            why,
            "core defect — REGRESSED after fix (severity lowered from High to Medium): minor regression"
        );
        assert_eq!(base_why(&why), "core defect");
    }

    #[test]
    fn adjudicator_ignores_residual_severity_on_resolved_cannot_tell_and_escalation() {
        let row = high_row();
        // Resolved and cannot-tell never apply residualSeverity.
        for status in ["resolved", "cannot-tell"] {
            let (_, why, down) = fate_of(
                &row,
                Some(&json!({
                    "status": status,
                    "currentLine": 10,
                    "note": "n",
                    "invariant": "inv",
                    "attack": "",
                    "residualSeverity": "Low"
                })),
            );
            assert_eq!(down, None, "{status}");
            assert!(!why.contains("severity lowered"), "{status}: {why}");
        }

        // Escalation attempt on Medium -> High is ignored.
        let med = LedgerRow {
            severity: "Medium".into(),
            ..row
        };
        let (_, why, down) = fate_of(
            &med,
            Some(&json!({
                "status": "still-open",
                "currentLine": 10,
                "note": "n",
                "invariant": "inv",
                "attack": "still breaks",
                "residualSeverity": "High"
            })),
        );
        assert_eq!(down, None);
        assert_eq!(why, "core defect — fix incomplete: still breaks");
    }

    #[test]
    fn high_downgraded_to_low_holds_block_until_red_team_settles_and_persists_after() {
        let mut state = base_state(vec![PriorFinding {
            row: high_row(),
            fate: Fate::Pending,
            located: false,
            contradicts: None,
            downgraded_from: None,
        }]);
        let notes = judge(
            &mut state.chain,
            &[adj_task(
                0,
                json!({
                    "status": "still-open",
                    "currentLine": 14,
                    "note": "core fixed",
                    "invariant": "inv",
                    "attack": "low-impact edge",
                    "residualSeverity": "Low"
                }),
            )],
        );
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(state.chain.priors[0].row.severity, "Low");
        assert_eq!(
            state.chain.priors[0].downgraded_from.as_deref(),
            Some("High")
        );
        // Before red-team settles, the pending downgrade still blocks the verdict.
        assert_eq!(report::verdict(&state), "Block");

        // Once red-team returns defeated=false, the Low downgrade stands and stops blocking.
        let schema = content::schema("attack").unwrap();
        let rt_answer = json!({"defeated": false, "attack": ""});
        craft_step::validate::check(&schema, Some(&rt_answer)).unwrap();
        let mut rt = Task::new(
            "red-team-0".into(),
            "rt".into(),
            "p".into(),
            Model::Opus,
            schema,
            TaskKind::RedTeam { prior: 0 },
        );
        rt.state = TaskState::Answered;
        rt.answer = Some(rt_answer);
        take_attacks(&mut state.chain, &[rt]);
        assert_eq!(state.chain.priors[0].downgraded_from, None);
        assert_eq!(state.chain.priors[0].row.severity, "Low");
        assert_eq!(report::verdict(&state), "Approve");

        let next = ledger(&state.chain, &[]);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].severity, "Low");
        assert_eq!(next[0].rounds_open, 2);
    }

    #[test]
    fn judge_sets_downgraded_from_only_for_critical_or_high_dropped_below_high() {
        let mut state = base_state(vec![
            PriorFinding {
                row: LedgerRow {
                    severity: "Critical".into(),
                    ..high_row()
                },
                fate: Fate::Pending,
                located: false,
                contradicts: None,
                downgraded_from: None,
            },
            PriorFinding {
                row: LedgerRow {
                    severity: "Medium".into(),
                    ..high_row()
                },
                fate: Fate::Pending,
                located: false,
                contradicts: None,
                downgraded_from: None,
            },
            PriorFinding {
                row: high_row(),
                fate: Fate::Pending,
                located: false,
                contradicts: None,
                downgraded_from: Some("High".into()),
            },
        ]);
        judge(
            &mut state.chain,
            &[
                // Critical -> High stays blocking: no downgraded_from.
                adj_task(
                    0,
                    json!({
                        "status": "still-open",
                        "currentLine": 10,
                        "note": "n",
                        "invariant": "inv",
                        "attack": "still high",
                        "residualSeverity": "High"
                    }),
                ),
                // Medium -> Low was never Critical/High: no downgraded_from.
                adj_task(
                    1,
                    json!({
                        "status": "still-open",
                        "currentLine": 10,
                        "note": "n",
                        "invariant": "inv",
                        "attack": "minor",
                        "residualSeverity": "Low"
                    }),
                ),
                // Stale downgraded_from cleared when re-judged without downgrade.
                adj_task(
                    2,
                    json!({
                        "status": "still-open",
                        "currentLine": 10,
                        "note": "n",
                        "invariant": "inv",
                        "attack": "still broken"
                    }),
                ),
            ],
        );
        assert_eq!(state.chain.priors[0].row.severity, "High");
        assert_eq!(state.chain.priors[0].downgraded_from, None);
        assert_eq!(state.chain.priors[1].row.severity, "Low");
        assert_eq!(state.chain.priors[1].downgraded_from, None);
        assert_eq!(state.chain.priors[2].row.severity, "High");
        assert_eq!(state.chain.priors[2].downgraded_from, None);
    }
}
