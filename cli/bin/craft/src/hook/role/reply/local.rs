//! The world the PR-reply check reads on this machine: git in the command's checkout, bounded, and
//! the run store the record writer files into (`integrations/shared/craft-log-run.mjs`), read line
//! by line with a malformed line passed over.

use std::fs::File;
use std::io::{BufRead, BufReader, ErrorKind};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use craft_review::git;

use super::command::Target;
use super::github;
use super::judge::{Pr, World};
use super::view::sha;
use crate::hook::bounded;
use crate::hook::counts::{clean, lenses_ran};
use crate::hook::record::{Detail, Line, detail};

const GIT_LIMIT: Duration = Duration::from_secs(5);

/// gh, git and the run store at `store` (none when no home names one).
pub struct Real {
    pub store: Option<PathBuf>,
}

impl World for Real {
    fn pr(&self, dir: &Path, target: &Target) -> Result<Option<Pr>, String> {
        github::pr(dir, target)
    }

    fn since(&self, dir: &Path, from: &str, head: &str) -> Result<Option<u64>, String> {
        if !(sha(head) && git::has_commit(dir, head)) {
            return Err(format!(
                "the PR's head {} is not in the checkout {}",
                short(head),
                dir.display()
            ));
        }
        if !(sha(from) && git::has_commit(dir, from)) {
            return Ok(None);
        }
        let mut cmd = Command::new("git");
        cmd.arg("-C")
            .arg(dir)
            .args(["rev-list", "--count", &format!("{from}..{head}")]);
        craft_review::cancel::no_prompt_env(&mut cmd);
        let out = bounded::output(cmd, GIT_LIMIT)?;
        let count = String::from_utf8_lossy(&out.stdout).trim().parse().ok();
        match count {
            Some(n) if out.status.success() => Ok(Some(n)),
            _ => Err(format!(
                "git rev-list cannot count the commits after {}",
                short(from)
            )),
        }
    }

    fn read_head(&self, head: &str) -> Result<bool, String> {
        let store = self.store.as_deref().ok_or(
            "neither HOME nor the passwd entry names a home, so there is no ~/.craft/runs",
        )?;
        read_head(store, head)
    }
}

pub fn short(sha: &str) -> &str {
    sha.get(..12).unwrap_or(sha)
}

/// Whether the store at `store` holds a finished craft:review run of `head`; an index not yet
/// written holds none.
pub fn read_head(store: &Path, head: &str) -> Result<bool, String> {
    let index = store.join("index.jsonl");
    let file = match File::open(&index) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(format!("{}: {e}", index.display())),
    };
    let mut reader = BufReader::new(file);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) => return Ok(false),
            Ok(_) => {}
            Err(e) => return Err(format!("{}: {e}", index.display())),
        }
        let Ok(line) = serde_json::from_slice::<Line>(&buf) else {
            continue;
        };
        if line.head.as_deref() == Some(head) && read(&line, detail(store, &line).as_ref()) {
            return Ok(true);
        }
    }
}

/// Whether `line`, with its detail file `detail`, is a finished craft:review run that read its
/// head: any depth and any scope, delta and light included, unlike the full review a PR's opening
/// asks for (realm @nick/craft, node #541) — but not nested, not on a dirty tree, not partial, not
/// INCOMPLETE or PARTIAL COVERAGE (a stopped run is INCOMPLETE), and with its lenses run.
pub fn read(line: &Line, detail: Option<&Detail>) -> bool {
    let Some(d) = detail else { return false };
    matches!(line.name.as_deref(), Some("review" | "cli-review"))
        && line.kind.as_deref() == Some("workflow")
        && line.nested != Some(true)
        && line.dirty != Some(true)
        && clean(line.verdict.as_deref())
        && d.partial != Some(true)
        && lenses_ran(line.verdict.as_deref(), d.lens_rounds.as_deref())
}

#[cfg(test)]
#[path = "local_tests.rs"]
mod tests;
