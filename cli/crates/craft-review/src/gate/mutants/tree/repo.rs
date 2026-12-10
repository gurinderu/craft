//! The checkout's copy made a git repository of its own, and git there kept to the copy (realm
//! @nick/craft, nodes #653, #936).

use std::ffi::{OsStr, OsString};
use std::path::Path;

/// Makes the copy at `to` a git repository of its own whose one commit holds every file in it.
///
/// # Errors
/// When git cannot make it, with git's last word, or when the copy's own repository is not there
/// once made ([`CopyGit::commit_all`]).
pub(in crate::gate::mutants) fn as_repo(to: &Path) -> Result<(), String> {
    let git = CopyGit::at(to)?;
    git.init()?;
    git.commit_all()
}

/// git over the copy at `to`, kept to the copy (realm @nick/craft, node #936): git looks for a
/// repository no higher than the copy ([`ceiling`]), and once the copy's own is made every call
/// names it outright, so a copy whose `.git` is gone is refused instead of read as a directory of
/// a repository around it — whose index and history `add` and `commit` would write.
struct CopyGit<'a> {
    to: &'a Path,
    ceiling: OsString,
}

impl<'a> CopyGit<'a> {
    fn at(to: &'a Path) -> Result<Self, String> {
        Ok(Self {
            to,
            ceiling: ceiling(to)?,
        })
    }

    fn init(&self) -> Result<(), String> {
        self.run(&[], &["init", "-q"])
    }

    /// Every file in the copy, committed in the copy's own repository.
    ///
    /// # Errors
    /// When the copy's `.git` is not a directory of its own — gone, a file or a link —, with that
    /// cause; when git fails, with its last word.
    fn commit_all(&self) -> Result<(), String> {
        let (dir, tree) = self.own()?;
        let pin = [dir.as_os_str(), tree.as_os_str()];
        // Forced: a file the checkout tracks though it matches an ignore rule is in the copy too.
        self.run(&pin, &["add", "-A", "--force"])?;
        self.run(
            &pin,
            &[
                "commit",
                "-q",
                "--no-verify",
                "--allow-empty",
                "-m",
                "craft: the checkout as the review read it",
            ],
        )
    }

    /// `--git-dir` and `--work-tree` naming the copy's own repository and the copy.
    fn own(&self) -> Result<(OsString, OsString), String> {
        let top =
            std::fs::canonicalize(self.to).map_err(|e| format!("{}: {e}", self.to.display()))?;
        let dot = top.join(".git");
        let wrong = match std::fs::symlink_metadata(&dot) {
            Ok(m) if m.is_dir() => None,
            Ok(m) if m.is_symlink() => Some("is a link".to_owned()),
            Ok(_) => Some("is no directory".to_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some("is gone".to_owned()),
            Err(e) => Some(format!("cannot be read ({e})")),
        };
        if let Some(wrong) = wrong {
            return Err(format!(
                "the copy's own repository {} {wrong}, so nothing was committed: git there would write into a repository around the copy",
                dot.display()
            ));
        }
        let flag = |name: &str, p: &Path| {
            let mut f = OsString::from(name);
            f.push(p);
            f
        };
        Ok((flag("--git-dir=", &dot), flag("--work-tree=", &top)))
    }

    fn run(&self, pin: &[&OsStr], args: &[&str]) -> Result<(), String> {
        match self.command(pin, args).output() {
            Ok(o) if o.status.success() => Ok(()),
            Ok(o) => Err(format!(
                "git {}: {}",
                args.first().unwrap_or(&""),
                crate::plain::line(&String::from_utf8_lossy(&o.stderr))
            )),
            Err(e) => Err(format!("git could not run: {e}")),
        }
    }

    /// git `args` in the copy, after the options `pin` names: no hook, no signature, a fixed
    /// identity, and none of the variables that locate a repository, which a hook git runs sets to
    /// the caller's own.
    fn command(&self, pin: &[&OsStr], args: &[&str]) -> std::process::Command {
        let mut cmd = std::process::Command::new("git");
        cmd.arg("-C").arg(self.to).args(pin);
        for c in [
            "core.hooksPath=/dev/null",
            "commit.gpgsign=false",
            "user.name=craft",
            "user.email=craft@localhost",
            "init.defaultBranch=main",
            "core.autocrlf=false",
            "gc.auto=0",
        ] {
            cmd.args(["-c", c]);
        }
        cmd.args(args);
        for var in crate::sources::REPO_VARS {
            cmd.env_remove(var);
        }
        cmd.env(CEILING, &self.ceiling);
        crate::cancel::no_prompt_env(&mut cmd);
        cmd
    }
}

pub(in crate::gate::mutants) const CEILING: &str = "GIT_CEILING_DIRECTORIES";

/// `GIT_CEILING_DIRECTORIES` for git run in the copy at `to` or beside it, in its parent (realm
/// @nick/craft, node #936): that parent and the directory above it, so git looks for a repository
/// neither above the copy nor above the parent where cargo-mutants starts — git never stops at
/// the directory it starts in, even when the list names it.
///
/// # Errors
/// When a directory cannot be named in the list (a path holding its separator).
pub(in crate::gate::mutants) fn ceiling(to: &Path) -> Result<OsString, String> {
    let whole = std::path::absolute(to).map_err(|e| format!("{}: {e}", to.display()))?;
    let parent = whole.parent().unwrap_or(&whole);
    let above = parent.parent().unwrap_or(parent);
    std::env::join_paths([parent, above]).map_err(|e| {
        format!(
            "{} cannot bound git's search for a repository ({CEILING}): {e}",
            parent.display()
        )
    })
}

#[cfg(test)]
mod command_tests;
#[cfg(test)]
mod tests;
