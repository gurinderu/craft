//! The consumer repository's own reviewing agents run as extra lenses (realm @nick/craft, nodes
//! #295, #414, #264), as `integrations/shared/review-extra-lenses.mjs` and `integrations/shared/review-extra-lens-run.mjs` run them:
//! named by the caller, or — on a light pass with none named — discovered among the roles the
//! session's project declares under `.claude/agents`; each runs once beside the first lens round on
//! its own agent, reviews the whole change, and its findings join the pool after the rounds, under
//! the first profile's rubric. A named one that cannot run is a coverage gap; a discovered one is
//! said, never a gap (realm @nick/craft, node #178).

use serde::{Deserialize, Serialize};
use serde_json::Value;

mod allowed;
mod discover;
mod dispatch;
mod files_read;
mod frontmatter;
mod missed;
mod present;
mod report;
mod request;
mod taken;
#[cfg(test)]
mod tests;

pub(crate) use allowed::{allow, alone, cut, discovered, editing, seek};
pub use discover::{DISCOVERY_SKIPPED, may_edit, pick_reviewers};
pub(crate) use discover::{chosen, declared};
pub(crate) use dispatch::tasks;
pub use frontmatter::{Definition, parse_definition};
pub(crate) use missed::not_reached;
pub use present::{Present, present};
pub use report::section;
pub use request::{agent_type_form, request};
pub(crate) use taken::{join, take};

/// How the extra lenses were chosen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    #[default]
    Off,
    Named,
    Discovered,
    /// Named by the reviewer's allowed list as `extra:<agent>` (realm @nick/craft, node #844).
    Listed,
}

impl How {
    /// Whether the lenses were named, by the run or by the reviewer's allowed list: one that does
    /// not run is a coverage gap.
    #[must_use]
    pub fn named(self) -> bool {
        matches!(self, Self::Named | Self::Listed)
    }
}

/// An extra lens that did not run, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failed {
    pub agent: String,
    pub why: String,
}

/// Why a run ended before its lenses, as the extra lenses' account names it, and whether the diff
/// had anything for them to review.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitNote {
    pub reason: String,
    pub needed: bool,
}

/// A run's extra lenses.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Extra {
    pub how: How,
    /// The agents to run: those named, or those discovery chose.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agents: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ran: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub failed: Vec<Failed>,
    /// What discovery read, when it chose none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub discovery: String,
    /// The lenses were reached: dispatched beside the first round.
    #[serde(default)]
    pub reached: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit: Option<ExitNote>,
    /// Their findings, held until the lens rounds end.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub found: Vec<Value>,
    /// Those the reviewer's allowed list does not name, each `extra:<agent>`: cut, or with
    /// `cut_widened` run by `--all-lenses` though the list would cut them (realm @nick/craft, node
    /// #844).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cut: Vec<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cut_widened: bool,
    /// Those the reviewer's allowed list names as `extra:<agent>`: one that does not run is a
    /// coverage gap — but one the run itself named too ([`Extra::asked`]) that dies, which is what
    /// the review needed, as without a list (realm @nick/craft, node #844).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub listed: Vec<String>,
    /// Under the reviewer's allowed list, those the run itself named, written even when none: one
    /// that dies is what the review needed, as without a list (realm @nick/craft, node #844).
    /// `None` without a list, or in a state saved before it was kept ([`Extra::asked`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asked: Option<Vec<String>>,
    /// Running alone, they all died once and stopped the run: dying whole again on its resume ends
    /// the run INCOMPLETE rather than stopping it once more ([`crate::stop::died`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub alone_stopped: bool,
    /// Those the allowed list names, to be checked against the agent files of the session's
    /// project before they run; read only at the start.
    #[serde(skip)]
    pub sought: Vec<String>,
}

impl Extra {
    /// Whether `agent` was named, by the run or by the reviewer's allowed list: one that does not
    /// run is a coverage gap.
    fn named(&self, agent: &str) -> bool {
        self.how.named() || self.listed.iter().any(|a| a == agent)
    }

    /// Whether the run itself named `agent`, under the reviewer's allowed list. A state saved with
    /// a list but before the run's own were kept apart has lost the run's request: each agent of
    /// a run that named any, or whose list replaced its request, counts as its own — a death the
    /// review needed is never read as a mere gap.
    fn asked(&self, agent: &str) -> bool {
        match &self.asked {
            Some(asked) => asked.iter().any(|a| a == agent),
            None => !self.listed.is_empty() && matches!(self.how, How::Named | How::Listed),
        }
    }

    /// Whether `agent` is one the reviewer's allowed list added, the run not naming it.
    fn listed_only(&self, agent: &str) -> bool {
        self.listed.iter().any(|a| a == agent) && !self.asked(agent)
    }

    /// Whether `agent`, which did not run, was what the review needed: one the run named — as
    /// without a list — unless the check of the list's names refused it before it ran.
    fn needed(&self, agent: &str) -> bool {
        let listed = self.listed.iter().any(|a| a == agent);
        let refused = listed && !self.agents.iter().any(|a| a == agent);
        !refused && (self.asked(agent) || (self.how == How::Named && !listed))
    }
}
