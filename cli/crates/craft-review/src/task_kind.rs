//! The review as a kind of run of the step protocol ([`craft_step::Kind`]): its tasks name the
//! review's agents and carry the CONSUMERS lines, an agent that could not
//! look fails at once, a batch verdict is checked beside the schema, and the CONSUMERS lines an
//! answer left unmarked are kept.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::agent::AgentKind;
use crate::state::{Task, TaskKind};
use crate::validate;

/// A review task's CONSUMERS lines and the memory records its prompt showed, kept right after its
/// kind in the state.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Marks {
    /// The CONSUMERS lines (`file:line`) its prompt lists, each of which its answer is to mark.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumers: Vec<String>,
    /// The CONSUMERS lines its taken answer left unmarked, reported as unchecked (realm
    /// @nick/craft, node #531).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unmarked: Vec<String>,
    /// The ids of the memory's records a lens's prompt showed, the only ones its set-aside may
    /// cite (realm @nick/craft, node #874); none in a state written before it, which cites none.
    #[serde(default, rename = "memoryShown", skip_serializing_if = "Vec::is_empty")]
    pub memory_shown: Vec<String>,
}

/// A review task's flags, kept last in the state.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Flags {
    /// All rubrics for this task are inlined in its prompt and it needs no external `skills/`
    /// directory on disk (realm `@nick/craft`, node #1046).
    #[serde(
        default,
        rename = "inlineOnly",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub inline_only: bool,
}

impl TaskKind {
    /// The lens a lens task or a critic's lens runs, and every profile it judges for: its own, then
    /// those it carries (realm @nick/craft, node #845); `None` for any other task.
    #[must_use]
    pub fn lens_members(&self) -> Option<(&str, Vec<&str>)> {
        match self {
            Self::Lens {
                profile,
                lens,
                with,
                ..
            }
            | Self::CriticLens {
                profile,
                lens,
                with,
                ..
            } => Some((
                lens,
                std::iter::once(profile)
                    .chain(with)
                    .map(String::as_str)
                    .collect(),
            )),
            Self::Scout { .. }
            | Self::Seam { .. }
            | Self::Dedup
            | Self::Verify { .. }
            | Self::VerifyBatch { .. }
            | Self::Adjudicate { .. }
            | Self::Touched { .. }
            | Self::CarryCheck { .. }
            | Self::Recall { .. }
            | Self::RedTeam { .. }
            | Self::MatchJudge
            | Self::RuleJudge
            | Self::Warmup
            | Self::Critic { .. }
            | Self::Extra { .. } => None,
        }
    }
}

impl craft_step::Kind for TaskKind {
    type Agent = AgentKind;
    type Marks = Marks;
    type Flags = Flags;

    fn tag(&self) -> &'static str {
        match self {
            Self::Scout { .. } => "scout",
            Self::Lens { .. } => "lens",
            Self::Seam { .. } => "seam",
            Self::Dedup => "dedup",
            Self::Verify { .. } => "verify",
            Self::VerifyBatch { .. } => "verifyBatch",
            Self::Adjudicate { .. } => "adjudicate",
            Self::Touched { .. } => "touched",
            Self::CarryCheck { .. } => "carryCheck",
            Self::Recall { .. } => "recall",
            Self::RedTeam { .. } => "redTeam",
            Self::MatchJudge => "matchJudge",
            Self::RuleJudge => "ruleJudge",
            Self::Warmup => "warmup",
            Self::Critic { .. } => "critic",
            Self::CriticLens { .. } => "criticLens",
            Self::Extra { .. } => "extra",
        }
    }

    fn wire(task: &Task) -> Vec<(&'static str, Value)> {
        if task.flags.inline_only {
            vec![("needsSkills", serde_json::json!(false))]
        } else {
            Vec::new()
        }
    }

    fn blocked(task: &Task, answer: &Value) -> Option<String> {
        crate::blocked::said(&task.schema, answer).map(|why| crate::blocked::failure(&why))
    }

    fn check(task: &Task, answer: &Value) -> Result<Value, String> {
        validate::check(task, Some(answer))
    }

    fn taken(task: &mut Task, answer: &Value) {
        // Reported as unchecked, never asked for again (realm @nick/craft, node #531).
        task.marks.unmarked = validate::unmarked(answer, &task.marks.consumers);
    }
}

#[cfg(test)]
mod tests {
    use craft_step::Kind;
    use serde_json::json;

    use crate::state::TaskKind;

    #[test]
    fn each_tag_is_the_kind_its_state_spells() {
        let s = String::new;
        for kind in [
            TaskKind::Scout { profile: s() },
            TaskKind::Lens {
                profile: s(),
                lens: s(),
                round: 1,
                slice: None,
                with: Vec::new(),
            },
            TaskKind::Seam { profile: s() },
            TaskKind::Dedup,
            TaskKind::Verify {
                finding: 0,
                voter: 0,
            },
            TaskKind::VerifyBatch {
                findings: Vec::new(),
            },
            TaskKind::Adjudicate { prior: 0 },
            TaskKind::Touched { priors: vec![0] },
            TaskKind::CarryCheck { prior: 0 },
            TaskKind::Recall { cut: 0, grouped: 0 },
            TaskKind::RedTeam { prior: 0 },
            TaskKind::MatchJudge,
            TaskKind::RuleJudge,
            TaskKind::Warmup,
            TaskKind::Critic { profile: s() },
            TaskKind::CriticLens {
                profile: s(),
                lens: s(),
                with: Vec::new(),
            },
            TaskKind::Extra { agent: s() },
        ] {
            assert_eq!(json!(kind)["kind"], json!(kind.tag()), "{kind:?}");
        }
    }
}
