//! The repository's own reviewers a list is written beside and read against (realm @nick/craft,
//! node #916): those discovery would pick among the session project's agent files today, read by
//! the binary itself — no agent and no task — and the files it could not read, never dropped
//! (node #910).

use std::path::Path;

use super::discover::{chosen, declared_files};

/// The reviewers discovery would pick today, and the agent files it could not read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Present {
    /// Each an agent type's name ([`super::agent_type_form`]), as discovery keeps it.
    pub agents: Vec<String>,
    /// Each a file name held to an agent type's characters, or `(the directory)`.
    pub unread: Vec<String>,
}

/// The reviewers discovery would pick for a review of `repo` from the session at `session`, and
/// the files it could not read; `None` when `repo` is not the session's project, where discovery
/// runs none.
#[must_use]
pub fn present(session: &Path, repo: &Path) -> Option<Present> {
    let files = declared_files(session, repo)?;
    Some(Present {
        agents: chosen(Some(&files.defs)).agents,
        unread: files.unread,
    })
}
