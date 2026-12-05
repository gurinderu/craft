//! What each dimension came to in a run: ran, with how many findings; not needed by the project,
//! with why; or NOT RUN with its reason. A dimension ran only through an answered task that names
//! its evidence; one turned off or kept from running by a red gate is NOT RUN and nothing more, and
//! an unavailable tool holds Approve at Warning without repeating on resume. Interrupted work
//! and missing evidence stay open for resume (realm @nick/craft, node #774).

use craft_step::TaskState;
use serde_json::Value;

use crate::kind::{AuditKind, has_evidence};
use crate::state::{AuditState, Task};

mod why;

use why::why_not;

/// What one dimension came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Ran {
        findings: usize,
    },
    /// It did not run; `open` when it could have: it holds an Approve at Warning and a resume
    /// buys it.
    NotRun {
        why: String,
        open: bool,
    },
    /// The agent explicitly could not run; repeating needs a new run after the environment changes.
    Unavailable {
        why: String,
    },
    NotNeeded {
        why: String,
    },
}

/// One dimension and what it came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    pub name: String,
    pub status: Status,
}

impl Said {
    /// Whether it did not run though it could.
    #[must_use]
    pub fn open(&self) -> bool {
        matches!(self.status, Status::NotRun { open: true, .. })
    }

    /// Whether it did not run, needed or not.
    #[must_use]
    pub fn not_run(&self) -> bool {
        matches!(
            self.status,
            Status::NotRun { .. } | Status::Unavailable { .. }
        )
    }

    /// Whether missing coverage caps an otherwise clean verdict.
    #[must_use]
    pub fn holds_warning(&self) -> bool {
        self.open() || matches!(self.status, Status::Unavailable { .. })
    }

    /// One line of the report: why it did not run is an agent's words as often as craft's, so one
    /// plain line ([`craft_review::plain::line`]).
    #[must_use]
    pub fn line(&self) -> String {
        let plain = craft_review::plain::line;
        match &self.status {
            Status::Ran { findings } => format!("{}: ran, {findings} finding(s)", self.name),
            Status::NotRun { why, .. } | Status::Unavailable { why } => {
                format!("{}: NOT RUN ({})", self.name, plain(why))
            }
            Status::NotNeeded { why } => format!("{}: {}", self.name, plain(why)),
        }
    }
}

/// The answer of a dimension's task that ran: answered, naming its evidence, its rubric read.
pub(crate) fn ran(t: &Task) -> Option<&Value> {
    t.answer.as_ref().filter(|a| {
        t.state == TaskState::Answered
            && has_evidence(a)
            && crate::prompts::rubric::unread(t, a).is_none()
    })
}

fn of(t: &Task, name: &str) -> bool {
    matches!(&t.kind, AuditKind::Dimension { name: n } if n == name)
}

/// What dimension `name` came to over `tasks`.
fn one(name: &str, tasks: &[Task]) -> Status {
    let mine: Vec<&Task> = tasks.iter().filter(|t| of(t, name)).collect();
    match mine.iter().rev().find_map(|t| ran(t)) {
        Some(a) => Status::Ran {
            findings: a
                .get("findings")
                .and_then(Value::as_array)
                .map_or(0, Vec::len),
        },
        // A run started under another craft may have selected one this one does not ship: no
        // resume can hand it out.
        None if !crate::prompts::ships(name) => Status::Unavailable {
            why: format!("this craft ships no dimension `{name}`, so it cannot hand it out"),
        },
        None if mine.last().is_some_and(|t| why::unavailable(t)) => Status::Unavailable {
            why: why_not(&mine),
        },
        None => Status::NotRun {
            why: why_not(&mine),
            open: true,
        },
    }
}

/// Whether dimension `name` needs another attempt (including its first).
#[must_use]
pub fn resumable(tasks: &[Task], name: &str) -> bool {
    matches!(one(name, tasks), Status::NotRun { open: true, .. })
}

/// What each dimension of `s` came to, those it hands out in their order then those not needed:
/// none for a run written before them or one with no file to audit.
#[must_use]
pub fn said(s: &AuditState) -> Vec<Said> {
    let Some(d) = &s.dimensions else {
        return Vec::new();
    };
    let fixed = if d.skipped {
        Some("skipped on request (`--no-dimensions`)")
    } else if s.gate.exit().is_some() {
        Some("gate red")
    } else {
        None
    };
    let mut out: Vec<Said> = d
        .selected
        .iter()
        .map(|n| Said {
            name: n.clone(),
            status: fixed.map_or_else(
                || one(n, &s.tasks),
                |why| Status::NotRun {
                    why: why.to_owned(),
                    open: false,
                },
            ),
        })
        .collect();
    out.extend(d.unneeded.iter().map(|u| Said {
        name: u.name.clone(),
        status: Status::NotNeeded { why: u.why.clone() },
    }));
    out
}

#[cfg(test)]
mod tests;
