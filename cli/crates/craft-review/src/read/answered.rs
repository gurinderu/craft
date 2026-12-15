//! What answered a lens task, as the run's task ledger says of the one attempt answered since the
//! task was last left open, so a read never names another attempt's. No host says which model
//! answered (realm @nick/craft, node #89), so a read is known by what was asked of which host: the
//! host and its version, the host's agent it ran on and where its prompt's body came from — an own
//! agent's, a Claude Code agent's in the message, none —, the model the request named — or, a
//! request naming none, the one the host runs that agent on — and the models the host said
//! answered, where one says them.

use std::collections::BTreeMap;
use std::path::Path;

use craft_step::ledger::{self, Attempt, Line};
use serde::{Deserialize, Serialize};

use crate::state::Task;

/// What answered one lens task.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Answered {
    /// The host that ran it: `opencode`, `codex`, `pi`.
    pub backend: String,
    /// The host's version; empty, it said none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub host_version: String,
    /// The model the request named; empty, the host's default.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub model: String,
    /// The host's default, when the request named no model; empty, it could not say.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub default_model: String,
    /// The models the host said answered; empty, it said none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<String>,
    /// The host's agent it ran on; empty, a host that names none.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub agent: String,
    /// Where its prompt's body came from (`own`, `claude-code:<agent>`, `bare`); empty, unknown.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub body: String,
}

impl Answered {
    fn of(a: Attempt) -> Self {
        let mut models = a.models;
        models.sort();
        models.dedup();
        Self {
            backend: a.backend,
            host_version: a.host_version.unwrap_or_default(),
            model: a.model.unwrap_or_default(),
            default_model: a.default_model.unwrap_or_default(),
            models,
            agent: a.agent.unwrap_or_default(),
            body: a.body.unwrap_or_default(),
        }
    }

    /// Why a read answered as `self` does not repeat one answered as `prior`; `None` when it does.
    #[must_use]
    pub fn differs(&self, prior: &Self) -> Option<&'static str> {
        if self.backend != prior.backend {
            Some("another host ran it")
        } else if self.host_version.is_empty() || prior.host_version.is_empty() {
            Some("the host's version is not known")
        } else if self.host_version != prior.host_version {
            Some("another version of the host ran it")
        } else if self.body.is_empty() || prior.body.is_empty() {
            Some("where it ran on the host is not known")
        } else if self.agent != prior.agent {
            Some("it ran on another agent of the host")
        } else if self.body != prior.body {
            Some("its prompt's body came from elsewhere")
        } else if self.model != prior.model {
            Some("another model was asked for")
        } else if self.model.is_empty()
            && (self.default_model.is_empty() || prior.default_model.is_empty())
        {
            Some("the host's default model is not known")
        } else if self.default_model != prior.default_model {
            Some("the host's default model changed")
        } else if self.models != prior.models {
            Some("another model answered")
        } else {
            None
        }
    }
}

/// What the task ledger held of a lens task left unanswered at a submit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Asked {
    /// This many answered attempts.
    Answered(usize),
    /// The ledger could not be read: no later attempt is ever taken to be the one answered.
    Unknown,
}

/// Each answered attempt of each task, by its id, as the task ledger in `dir` holds them; a task
/// with none is absent. `None` when the ledger cannot be read whole — a line that does not read
/// may be an answered attempt —, so nothing that answered is known.
pub(super) fn answered_by(dir: &Path) -> Option<BTreeMap<String, Vec<Answered>>> {
    let read = ledger::read(dir).ok().filter(|r| r.skipped == 0)?;
    let mut out: BTreeMap<String, Vec<Answered>> = BTreeMap::new();
    for line in read.lines {
        if let Line::Attempt(a) = line
            && a.got == "answered"
        {
            out.entry(a.id.clone()).or_default().push(Answered::of(a));
        }
    }
    Some(out)
}

/// What gave `task` the answer it settled with: the one answered attempt the ledger gained since
/// the last submit that left the task unanswered (`asked`). A task asked again — an answer
/// refused, a stop that held it — keeps its earlier attempts' lines, and the line of the attempt
/// whose answer was taken may never have landed (a driver killed before writing it): unless
/// exactly one answered line came since, it is unknown, never another attempt's.
pub(super) fn answered(
    task: &Task,
    by: Option<&BTreeMap<String, Vec<Answered>>>,
    asked: &BTreeMap<String, Asked>,
) -> Option<Answered> {
    let lines = by?.get(&task.id).map_or(&[][..], Vec::as_slice);
    let seen = match asked.get(&task.id) {
        None => 0,
        Some(Asked::Answered(n)) => *n,
        Some(Asked::Unknown) => return None,
    };
    match lines.get(seen..) {
        Some([one]) => Some(one.clone()),
        _ => None,
    }
}
