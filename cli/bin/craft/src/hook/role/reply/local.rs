//! The world the PR-reply check reads on this machine: gh and git in the command's checkout, each
//! call bounded within one deadline for the whole check, and the run store ([`super::store`]).

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use super::command::Target;
use super::deadline::{Deadline, TOTAL};
use super::github::Gh;
use super::judge::{Pr, World};
use super::store::read_head;
use super::view::sha;
use crate::hook::bounded;

const GIT_LIMIT: Duration = Duration::from_secs(5);

/// gh, git and the run store at `store` (none when no home names one), within `deadline`.
pub struct Real {
    pub store: Option<PathBuf>,
    pub deadline: Deadline,
    pub gh: OsString,
}

impl Real {
    /// This machine's `gh`, git and run store, the deadline starting now.
    pub fn new(store: Option<PathBuf>) -> Self {
        Self {
            store,
            deadline: Deadline::after(TOTAL),
            gh: "gh".into(),
        }
    }

    /// `git -C <dir> <args>`, local only (no lazy fetch, no prompt), within the deadline.
    fn git(&self, dir: &Path, args: &[&str]) -> Result<Output, String> {
        let mut cmd = Command::new("git");
        cmd.arg("-C")
            .arg(dir)
            .args(args)
            .env("GIT_NO_LAZY_FETCH", "1");
        craft_review::cancel::no_prompt_env(&mut cmd);
        bounded::output(cmd, self.deadline.bound(GIT_LIMIT)?)
    }

    /// Whether `rev` names a commit in the checkout at `dir`.
    fn has(&self, dir: &Path, rev: &str) -> Result<bool, String> {
        let rev = format!("{rev}^{{commit}}");
        let out = self.git(dir, &["rev-parse", "--verify", "--quiet", &rev])?;
        Ok(out.status.success())
    }
}

impl World for Real {
    fn pr(&self, dir: &Path, target: &Target) -> Result<Option<Pr>, String> {
        let gh = Gh {
            program: &self.gh,
            deadline: &self.deadline,
        };
        gh.pr(dir, target)
    }

    /// Without `origin/<base>` in the checkout (this hook fetches nothing), the base branch's
    /// commits a merge brought in count as fixes; the merges themselves never do.
    fn since(
        &self,
        dir: &Path,
        from: &str,
        head: &str,
        base: Option<&str>,
    ) -> Result<Option<u64>, String> {
        if !(sha(head) && self.has(dir, head)?) {
            return Err(format!(
                "the PR's head {} is not in the checkout {}",
                short(head),
                dir.display()
            ));
        }
        if !(sha(from) && self.has(dir, from)?) {
            return Ok(None);
        }
        let mut args = vec![
            "rev-list".to_owned(),
            "--count".to_owned(),
            "--no-merges".to_owned(),
            format!("{from}..{head}"),
        ];
        if let Some(base) = base.map(|b| format!("refs/remotes/origin/{b}"))
            && self.has(dir, &base)?
        {
            args.push(format!("^{base}"));
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        // A failing git prints no count.
        let out = self.git(dir, &args)?;
        let count = String::from_utf8_lossy(&out.stdout).trim().parse();
        count.map(Some).map_err(|e| {
            format!(
                "git rev-list cannot count the commits after {} ({e})",
                short(from)
            )
        })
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

#[cfg(test)]
#[path = "local_tests.rs"]
mod tests;
