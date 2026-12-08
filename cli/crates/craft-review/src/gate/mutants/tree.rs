//! The checkout as the mutants run on it (realm @nick/craft, node #653): cargo-mutants copies only
//! the cargo workspace it is pointed at, so a crate that reads a file above the workspace (craft's
//! `include_str!` of the repository's `content/`) does not build in its copy, and no mutant is
//! tested. The worker copies the whole checkout instead — every file git tracks or would track
//! (`--exclude-standard`), as it stands in the working tree, so the review's uncommitted edits are
//! in it — and runs cargo-mutants `--in-place` in that copy, which nothing else reads. `.git` and
//! ignored files (a `target/`) are left out, as cargo-mutants leaves them out of its own copy; a
//! nested repository (a submodule, an untracked clone or worktree) is listed by its own git. A path
//! git lists more than once (an unmerged path's stages, a tracked file a directory replaced) is
//! copied once, the first time: no `--deduplicate`, which a git before 2.31 refuses.
//!
//! The copy is a git repository of its own ([`as_repo`]): a test that asks git for the checkout's
//! files (`git ls-files`, `git rev-parse`) gets the copy's, uncommitted edits included, from one
//! commit made with a fixed identity, no hook and no signature. Not a worktree, which would write
//! into the checkout's own `.git`, nor a clone, which leaves the uncommitted edits out.
//!
//! What the copy does not carry: a dependency by a relative `path =` that leaves the checkout
//! resolves from the copy's place, not the checkout's, and `--in-place` rewrites no such path, so
//! a workspace that reaches above its checkout so does not build there.
//!
//! Nothing is ever written through a symbolic link: a listed path beyond a link in the checkout is
//! left out, as git itself reads it as deleted; every entry of the copy is made new, refused where
//! one stands; a link is made again only so that it cannot reach the checkout — one into the
//! checkout points at the copy's own counterpart, one to a file outside it becomes a copy of that
//! file, one to a directory outside it stays a link there (git never names a path beyond it, so
//! cargo-mutants mutates nothing through it), and one that resolves nowhere is left out.

use std::ffi::OsStr;
use std::io::{Error, ErrorKind};
use std::path::{Component, Path, PathBuf};

/// Copies the checkout at `top` into `to`, which must not exist yet.
///
/// # Errors
/// When git cannot list the files, or one of them cannot be copied.
pub(super) fn copy(top: &Path, to: &Path) -> Result<(), String> {
    let at = |p: &Path, e: Error| format!("{}: {e}", p.display());
    std::fs::create_dir(to).map_err(|e| at(to, e))?;
    let copier = Copier {
        top: std::fs::canonicalize(top).map_err(|e| at(top, e))?,
        to: std::fs::canonicalize(to).map_err(|e| at(to, e))?,
    };
    copier.listed(Path::new(""))
}

/// The checkout and its copy, both canonical.
struct Copier {
    top: PathBuf,
    to: PathBuf,
}

impl Copier {
    /// The files git lists in the checkout's directory `dir`, copied.
    fn listed(&self, dir: &Path) -> Result<(), String> {
        let listed = crate::git::git_bytes(
            &self.top.join(dir),
            &[
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ],
        )
        .map_err(|e| format!("git could not list the checkout's files: {e}"))?;
        for raw in listed.split(|b| *b == 0).filter(|p| !p.is_empty()) {
            let Some(name) = os_path(raw) else { continue };
            let rel = dir.join(name);
            self.entry(&rel)
                .map_err(|e| format!("copying {}: {e}", rel.display()))?;
        }
        Ok(())
    }

    /// One listed path, repository-relative.
    fn entry(&self, rel: &Path) -> Result<(), String> {
        if !rel.components().all(|c| matches!(c, Component::Normal(_))) || self.beyond_link(rel) {
            return Ok(());
        }
        let (src, dest) = (self.top.join(rel), self.to.join(rel));
        // Listed again: an unmerged path's stages, a tracked file a directory replaced (listed as
        // `a` and as `a/x`), a path a directory's own listing already copied.
        if std::fs::symlink_metadata(&dest).is_ok() {
            return Ok(());
        }
        let meta = match std::fs::symlink_metadata(&src) {
            Ok(m) => m,
            // Gone from the working tree, or a directory above it replaced by a file.
            Err(e) if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
                return Ok(());
            }
            Err(e) => return Err(e.to_string()),
        };
        self.parents(rel).map_err(|e| e.to_string())?;
        if meta.is_symlink() {
            return self.link(&src, &dest).map_err(|e| e.to_string());
        }
        if meta.is_dir() {
            // A nested repository: the outer git lists nothing under it, so nothing made it yet.
            std::fs::create_dir(&dest).map_err(|e| e.to_string())?;
            return self.listed(rel);
        }
        if meta.is_file() {
            return self.file(&src, &dest).map_err(|e| e.to_string());
        }
        Ok(())
    }

    /// Whether a directory above `rel` in the checkout is a symbolic link.
    fn beyond_link(&self, rel: &Path) -> bool {
        rel.ancestors()
            .skip(1)
            .filter(|a| !a.as_os_str().is_empty())
            .any(|a| std::fs::symlink_metadata(self.top.join(a)).is_ok_and(|m| m.is_symlink()))
    }

    /// The directories above `rel` in the copy, each made where missing and refused where
    /// anything but a directory stands.
    fn parents(&self, rel: &Path) -> std::io::Result<()> {
        let mut above: Vec<&Path> = rel.ancestors().skip(1).collect();
        above.reverse();
        for a in above.into_iter().filter(|a| !a.as_os_str().is_empty()) {
            let dest = self.to.join(a);
            match std::fs::symlink_metadata(&dest) {
                Ok(m) if m.is_dir() => {}
                Ok(_) => return Err(Error::other(format!("{} is no directory", dest.display()))),
                // Missing, or unreadable — making it then says what is wrong.
                Err(_) => std::fs::create_dir(&dest)?,
            }
        }
        Ok(())
    }

    /// A link made again so that it cannot reach the checkout.
    fn link(&self, src: &Path, dest: &Path) -> std::io::Result<()> {
        let Ok(target) = std::fs::canonicalize(src) else {
            return Ok(());
        };
        if let Ok(inside) = target.strip_prefix(&self.top) {
            return symlink(&self.to.join(inside), dest);
        }
        // A directory holding the checkout: through it the checkout is reached again.
        if self.top.starts_with(&target) {
            return Ok(());
        }
        if target.is_file() {
            return self.file(&target, dest);
        }
        symlink(&target, dest)
    }

    /// `src`'s bytes and permissions into `dest`, made new inside the copy: never onto an entry
    /// that stands, nor through a link, nor onto `src` itself.
    fn file(&self, src: &Path, dest: &Path) -> std::io::Result<()> {
        inside_and_apart(src, dest, &self.to)?;
        let mut from = open_regular(src)?;
        let mut into = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(dest)?;
        std::io::copy(&mut from, &mut into)?;
        into.set_permissions(from.metadata()?.permissions())
    }
}

/// `path` opened for reading only if it is a regular file: opened without blocking, so a FIFO
/// put in its place after it was looked at cannot hold the worker, then refused as no file.
pub(super) fn open_regular(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(
        &mut options,
        nix::fcntl::OFlag::O_NONBLOCK.bits(),
    );
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(Error::other(format!(
            "{} is not a regular file",
            path.display()
        )));
    }
    Ok(file)
}

/// Makes the copy at `to` a git repository of its own whose one commit holds every file in it.
///
/// # Errors
/// When git cannot make it, with git's last word.
pub(super) fn as_repo(to: &Path) -> Result<(), String> {
    let run = |args: &[&str]| match git_in(to, args).output() {
        Ok(o) if o.status.success() => Ok(()),
        Ok(o) => Err(format!(
            "git {}: {}",
            args.first().unwrap_or(&""),
            crate::plain::line(&String::from_utf8_lossy(&o.stderr))
        )),
        Err(e) => Err(format!("git could not run: {e}")),
    };
    run(&["init", "-q"])?;
    // Forced: a file the checkout tracks though it matches an ignore rule is in the copy too.
    run(&["add", "-A", "--force"])?;
    run(&[
        "commit",
        "-q",
        "--no-verify",
        "--allow-empty",
        "-m",
        "craft: the checkout as the review read it",
    ])
}

/// The toolchain file rustup reads for the workspace `workspace` of the checkout at `top` — the
/// nearest `rust-toolchain` or `rust-toolchain.toml` from it up to `/`, above the checkout too, as
/// rustup reads it from there — copied beside the copy, where cargo-mutants starts, or wherever
/// `to` names — the probe's directory (realm @nick/craft, node #653): rustup picks a toolchain
/// from the directory a command starts in, and hands it to every cargo that command runs.
pub(super) fn carry_toolchain(top: &Path, workspace: &str, to: &Path) -> std::io::Result<()> {
    let from = std::path::absolute(top.join(workspace))?;
    for dir in from.ancestors() {
        for name in ["rust-toolchain", "rust-toolchain.toml"] {
            let file = dir.join(name);
            if std::fs::metadata(&file).is_ok_and(|m| m.is_file()) {
                return std::fs::copy(&file, to.join(name)).map(drop);
            }
        }
    }
    Ok(())
}

/// git `args` in the copy at `to`: no hook, no signature, a fixed identity, and none of the
/// variables that locate a repository, which a hook git runs sets to the caller's own.
fn git_in(to: &Path, args: &[&str]) -> std::process::Command {
    let mut cmd = std::process::Command::new("git");
    cmd.arg("-C").arg(to);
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
    crate::cancel::no_prompt_env(&mut cmd);
    cmd
}

/// Refuses a `dest` whose directory resolves outside `root`, or that resolves to `src`.
pub(super) fn inside_and_apart(src: &Path, dest: &Path, root: &Path) -> std::io::Result<()> {
    let (Some(dir), Some(name)) = (dest.parent(), dest.file_name()) else {
        return Err(Error::other(format!("{} names no file", dest.display())));
    };
    let resolved = std::fs::canonicalize(dir)?.join(name);
    if !resolved.starts_with(root) {
        return Err(Error::other(format!(
            "{} resolves outside the copy",
            dest.display()
        )));
    }
    if std::fs::canonicalize(src).is_ok_and(|s| s == resolved) {
        return Err(Error::other(format!(
            "{} would be copied onto itself",
            src.display()
        )));
    }
    Ok(())
}

/// A name git printed with `-z`, its bytes as they are, without the slash git ends a nested
/// repository's name with.
#[cfg(unix)]
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature it shares with the reading elsewhere, which leaves a name out"
)]
fn os_path(raw: &[u8]) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    Some(PathBuf::from(OsStr::from_bytes(
        raw.strip_suffix(b"/").unwrap_or(raw),
    )))
}

/// Elsewhere a name that is no UTF-8 is left out: the mutants run only on Unix hosts
/// ([`super::launch`]).
#[cfg(not(unix))]
fn os_path(raw: &[u8]) -> Option<PathBuf> {
    let raw = raw.strip_suffix(b"/").unwrap_or(raw);
    std::str::from_utf8(raw)
        .ok()
        .map(|s| PathBuf::from(OsStr::new(s)))
}

#[cfg(unix)]
fn symlink(target: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, at)
}

/// The mutants run only on Unix hosts ([`super::launch`]); elsewhere a link is not made.
#[cfg(not(unix))]
fn symlink(_target: &Path, _at: &Path) -> std::io::Result<()> {
    Err(Error::other("symbolic links are copied on Unix only"))
}

#[cfg(test)]
mod tests;
