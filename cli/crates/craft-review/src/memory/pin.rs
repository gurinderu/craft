//! The memory backend a repository pins, as the memory skill's rule 1 reads it: `CRAFT_MEMORY`,
//! else the first `craft-memory:` line of AGENTS.md, else of CLAUDE.md, at the repository's top
//! level. The binary reads it once and hands it to the recall in its prompt, since a recall agent
//! may see neither the environment nor those files (realm @nick/craft, node #923); the hosts'
//! drivers read it to choose the recall's agent and to refuse a recall that cannot reach the store.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The environment variable that pins the memory backend ahead of any file.
pub const ENV: &str = "CRAFT_MEMORY";

/// The files a `craft-memory:` line is read from, in order, at the repository's top level.
const FILES: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];

/// A pinned memory backend and where it was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pinned {
    pub value: String,
    pub from: String,
}

impl Pinned {
    /// Whether it pins an MCP store: `mcp`, `mcp <server>` or `mcp <server> <store>` (the memory
    /// skill's rule 1; more words are no value at all).
    #[must_use]
    pub fn mcp(&self) -> bool {
        let words: Vec<&str> = self.value.split_whitespace().collect();
        words.first() == Some(&"mcp") && words.len() <= 3
    }
}

/// The backend `root` pins: `env` when set and not blank, else the first `craft-memory:` line of
/// AGENTS.md, else of CLAUDE.md.
#[must_use]
pub fn pinned(env: Option<&str>, root: &Path) -> Option<Pinned> {
    if let Some(value) = env.map(str::trim).filter(|v| !v.is_empty()) {
        return Some(Pinned {
            value: value.to_owned(),
            from: ENV.to_owned(),
        });
    }
    FILES.iter().find_map(|file| {
        let text = std::fs::read_to_string(root.join(file)).ok()?;
        let value = text
            .lines()
            .find_map(|l| l.trim_start().strip_prefix("craft-memory:"))?;
        Some(Pinned {
            value: value.trim().to_owned(),
            from: format!("the craft-memory line in {file}"),
        })
    })
}

/// The top level of the working tree `repo` is in, where the pin is read.
#[must_use]
pub fn top(repo: &Path) -> PathBuf {
    crate::git::toplevel(repo).unwrap_or_else(|_| repo.to_path_buf())
}

/// The backend the repository at `repo` pins, `CRAFT_MEMORY` of this process first.
#[must_use]
pub fn pinned_in(repo: &Path) -> Option<Pinned> {
    pinned(std::env::var(ENV).ok().as_deref(), &top(repo))
}

/// The recall prompt's line naming the backend the binary read, or that none is pinned.
#[must_use]
pub fn prompt_line(pin: Option<&Pinned>) -> String {
    match pin {
        Some(p) => format!(
            "the project pins `{}` ({}). That is the explicit setting of the backend order below, read for you: use exactly that backend, and that store when it names one, whatever the files or the environment you can see say — never another in its place; when it is unavailable to you, refused or unknown, say so as the answer's `why` asks below.",
            p.value, p.from
        ),
        None => format!(
            "no explicit setting is pinned — neither `{ENV}` nor a `craft-memory:` line in AGENTS.md or CLAUDE.md at the repository's top level — so the backend order below starts after it."
        ),
    }
}

#[cfg(test)]
#[path = "pin_tests.rs"]
mod tests;
