//! The audit as a kind of run of the step protocol ([`craft_step::Kind`]): what each of its tasks is
//! for, and a lens that said it could not look failed rather than read as a clean batch.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What an audit task's answer is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AuditKind {
    /// The one read of the project's memory, shared by every pass.
    Recall {
        cut: usize,
        grouped: usize,
    },
    /// The review's decision-match or project-rule judge.
    Match,
    Rule,
    /// The lens `lens` of `profile` over its part's batch `batch`.
    Lens {
        profile: String,
        lens: String,
        batch: usize,
    },
    /// The verifier of the pooled findings `findings` (their indices in the pool), all `profile`'s.
    Verify {
        profile: String,
        findings: Vec<usize>,
    },
    /// The language-independent dimension `name` over the whole audited scope (realm @nick/craft,
    /// node #774).
    Dimension {
        name: String,
    },
}

/// An audit task's own fields: none.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Nothing {}

impl craft_step::Kind for AuditKind {
    type Agent = craft_review::agent::AgentKind;
    type Marks = crate::prompts::rubric::Rubric;
    type Flags = Nothing;

    fn tag(&self) -> &'static str {
        match self {
            Self::Recall { .. } => "recall",
            Self::Match => "match",
            Self::Rule => "rule",
            Self::Lens { .. } => "lens",
            Self::Verify { .. } => "verify",
            Self::Dimension { .. } => "dimension",
        }
    }

    /// A lens or verifier that said it could not read the code fails, its batch unread.
    fn blocked(task: &craft_step::Task<Self>, answer: &Value) -> Option<String> {
        // Keep a partial dimension's candidates for independent verification (#714).
        // Its missing criteria still make the dimension incomplete in report and record.
        if matches!(task.kind, Self::Dimension { .. })
            && crate::prompts::rubric::unread(task, answer).is_some()
            && answer
                .get("findings")
                .and_then(Value::as_array)
                .is_some_and(|f| !f.is_empty())
        {
            return None;
        }
        crate::prompts::rubric::unread(task, answer).or_else(|| {
            craft_review::blocked::said(&task.schema, answer)
                .map(|why| craft_review::blocked::failure(&why))
        })
    }

    /// A verifier's answer carries every finding of its batch exactly once, as the review holds
    /// its batches; one that skips, repeats or misnumbers a finding is refused and asked again. A
    /// dimension's names what it read and ran: one without an `Evidence:` line is refused and asked
    /// again, never read as a dimension that ran.
    fn check(task: &craft_step::Task<Self>, answer: &Value) -> Result<Value, String> {
        let answer = craft_step::validate::check(&task.schema, Some(answer))?;
        match &task.kind {
            Self::Verify { findings, .. } => {
                craft_step::validate::batch_indices(&answer, findings.len())?;
            }
            Self::Dimension { .. } if !has_evidence(&answer) => {
                return Err(
                    "`evidence` needs an Evidence: line with content: name what you read and \
                     what you ran over the audited scope"
                        .into(),
                );
            }
            Self::Lens { .. }
            | Self::Dimension { .. }
            | Self::Recall { .. }
            | Self::Match
            | Self::Rule => {}
        }
        Ok(answer)
    }
}

/// Whether a dimension's `answer` carries a nonempty `Evidence:` line (realm @nick/craft, #92).
#[must_use]
pub fn has_evidence(answer: &Value) -> bool {
    answer
        .get("evidence")
        .and_then(Value::as_str)
        .is_some_and(|e| {
            e.lines().any(|line| {
                line.trim_start()
                    .strip_prefix("Evidence:")
                    .is_some_and(|content| !content.trim().is_empty())
            })
        })
}

#[cfg(test)]
mod tests {
    use craft_step::{Kind, Model, Task};
    use serde_json::json;

    use super::AuditKind;

    fn lens() -> AuditKind {
        AuditKind::Lens {
            profile: "rust".into(),
            lens: "safety".into(),
            batch: 2,
        }
    }

    #[test]
    fn each_tag_is_the_kind_its_state_spells() {
        let verify = AuditKind::Verify {
            profile: "rust".into(),
            findings: vec![0, 3],
        };
        for kind in [lens(), verify] {
            assert_eq!(json!(kind)["kind"], json!(kind.tag()), "{kind:?}");
        }
        assert_eq!(json!(lens())["batch"], 2);
    }

    #[test]
    fn a_dimensions_answer_without_evidence_is_refused_and_one_with_it_taken() {
        let schema = crate::prompts::dimension_schema().unwrap();
        let dim = AuditKind::Dimension {
            name: "architecture".into(),
        };
        assert_eq!(dim.tag(), "dimension");
        assert_eq!(json!(dim)["name"], "architecture");
        let task = Task::new("d".into(), "d".into(), "p".into(), Model::Opus, schema, dim);
        let with = |e: &str| json!({"lens": "architecture", "findings": [], "evidence": e});
        for valid in [
            "Evidence: read src/",
            "Summary\n  Evidence: read src/\nDone",
        ] {
            AuditKind::check(&task, &with(valid)).unwrap();
        }
        for blank in [
            "",
            "  \n",
            "done",
            "Evidence:",
            "Evidence: \nDone",
            "No Evidence: read src/",
        ] {
            let why = AuditKind::check(&task, &with(blank)).unwrap_err();
            assert!(why.contains("Evidence: line with content"), "{why}");
        }
        let missing = json!({"lens": "architecture", "findings": []});
        AuditKind::check(&task, &missing).unwrap_err();
    }

    #[test]
    fn a_lens_that_could_not_look_is_blocked_and_one_that_looked_is_not() {
        let schema = craft_review::content::schema("findings").unwrap();
        let task = Task::new(
            "lens".into(),
            "l".into(),
            "p".into(),
            Model::Opus,
            schema,
            lens(),
        );
        let said = json!({"lens": "safety", "findings": [], "blocked": {"couldNotLook": true, "what": "sandbox"}});
        let why = AuditKind::blocked(&task, &said).unwrap();
        assert!(why.contains("sandbox"), "{why}");
        let looked = json!({"lens": "safety", "findings": [], "blocked": {"couldNotLook": false}});
        assert_eq!(AuditKind::blocked(&task, &looked), None);
    }

    fn verdict(index: u64) -> serde_json::Value {
        json!({"index": index, "refuted": false, "citedLineMatches": true, "reachable": true,
            "premiseSupported": true, "behaviourIntended": false, "narrowEdgeCase": false, "testStrengthOnly": false, "harmSupported": true,
            "confirmedHarmLevel": "outage", "reason": "r"})
    }

    #[test]
    fn a_verifier_answer_skipping_misnumbering_or_lacking_a_finding_is_refused_and_a_whole_one_taken()
     {
        let verify = AuditKind::Verify {
            profile: "rust".into(),
            findings: vec![4, 7],
        };
        let schema = crate::prompts::verify_schema().unwrap();
        let task = Task::new(
            "v".into(),
            "v".into(),
            "p".into(),
            Model::Opus,
            schema,
            verify,
        );
        let of =
            |at: &[u64]| json!({"verdicts": at.iter().map(|&i| verdict(i)).collect::<Vec<_>>()});
        AuditKind::check(&task, &of(&[1, 0])).unwrap();
        for (bad, says) in [
            (of(&[0]), "no verdict for index 1"),
            (of(&[0, 7]), "index 7 is not a finding"),
            (of(&[0, 0]), "appears twice"),
            (of(&[]), "no verdict for index 0"),
        ] {
            let why = AuditKind::check(&task, &bad).unwrap_err();
            assert!(why.contains(says), "{bad}: {why}");
        }
    }
}
