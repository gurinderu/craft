//! The checkout as the mutants run on it (realm @nick/craft, node #653): cargo-mutants copies only
//! the cargo workspace it is pointed at, so a crate that reads a file above the workspace (craft's
//! `include_str!` of the repository's `content/`) does not build in its copy, and no mutant is
//! tested. The worker copies the whole checkout instead — every file git tracks or would track
//! (`--exclude-standard`), as it stands in the working tree, so the review's uncommitted edits are
//! in it — and runs cargo-mutants `--in-place` in that copy, which nothing else reads. `.git` and
//! ignored files (a `target/`) are left out, as cargo-mutants leaves them out of its own copy.

use std::path::Path;

/// Copies the checkout at `top` into `to`, which must not exist yet.
///
/// # Errors
/// When git cannot list the files, or one of them cannot be copied.
pub(super) fn copy(top: &Path, to: &Path) -> Result<(), String> {
    let listed = crate::git::git_bytes(
        top,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )
    .map_err(|e| format!("git could not list the checkout's files: {e}"))?;
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for path in listed.split(|b| *b == 0).filter(|p| !p.is_empty()) {
        let rel = String::from_utf8_lossy(path);
        entry(&top.join(&*rel), &to.join(&*rel)).map_err(|e| format!("copying {rel}: {e}"))?;
    }
    Ok(())
}

/// One listed path: a file copied, a symbolic link made again as one, a directory (a submodule
/// git lists as one entry) copied whole but its `.git`; a tracked file the working tree deleted
/// is no part of it.
fn entry(from: &Path, to: &Path) -> std::io::Result<()> {
    let meta = match std::fs::symlink_metadata(from) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
    };
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent)?;
    }
    if meta.is_symlink() {
        return link(&std::fs::read_link(from)?, to);
    }
    if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for child in std::fs::read_dir(from)? {
            let child = child?;
            if child.file_name() != ".git" {
                entry(&child.path(), &to.join(child.file_name()))?;
            }
        }
        return Ok(());
    }
    std::fs::copy(from, to).map(drop)
}

#[cfg(unix)]
fn link(target: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, at)
}

/// The mutants run only on Unix hosts ([`super::launch`]); elsewhere a link is not made.
#[cfg(not(unix))]
fn link(_target: &Path, _at: &Path) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "symbolic links are copied on Unix only",
    ))
}

#[cfg(all(test, unix))]
mod tests {
    use super::copy;
    use crate::gate::tests::git;

    #[test]
    fn the_copy_holds_what_git_tracks_or_would_and_not_what_it_ignores() {
        let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = top.path();
        git(t, &["init", "-q", "-b", "main"]);
        std::fs::create_dir_all(t.join("ws/src")).unwrap();
        std::fs::write(t.join(".gitignore"), "target\n").unwrap();
        std::fs::write(t.join("data.txt"), "above\n").unwrap();
        std::fs::write(t.join("ws/src/lib.rs"), "pub fn f() {}\n").unwrap();
        std::fs::write(t.join("gone.txt"), "x").unwrap();
        std::os::unix::fs::symlink("data.txt", t.join("link.txt")).unwrap();
        git(t, &["add", "."]);
        git(t, &["commit", "-qm", "init"]);
        std::fs::remove_file(t.join("gone.txt")).unwrap();
        std::fs::write(t.join("ws/src/lib.rs"), "pub fn f() { g() }\n").unwrap();
        std::fs::write(t.join("new.txt"), "untracked\n").unwrap();
        std::fs::create_dir_all(t.join("ws/target")).unwrap();
        std::fs::write(t.join("ws/target/big"), "built").unwrap();
        let to = out.path().join("tree");
        copy(t, &to).unwrap();
        let read = |p: &str| std::fs::read_to_string(to.join(p)).ok();
        assert_eq!(read("data.txt").as_deref(), Some("above\n"));
        assert_eq!(
            read("ws/src/lib.rs").as_deref(),
            Some("pub fn f() { g() }\n"),
            "as it stands, not as committed"
        );
        assert_eq!(read("new.txt").as_deref(), Some("untracked\n"));
        assert_eq!(
            std::fs::read_link(to.join("link.txt")).unwrap(),
            std::path::Path::new("data.txt")
        );
        assert!(!to.join("ws/target").exists(), "ignored files stay out");
        assert!(!to.join(".git").exists());
        assert!(!to.join("gone.txt").exists());
    }

    #[test]
    fn a_submodule_listed_as_one_entry_is_copied_whole_but_its_git() {
        let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let t = top.path();
        git(t, &["init", "-q", "-b", "main"]);
        let sub = t.join("sub");
        std::fs::create_dir_all(sub.join("src")).unwrap();
        git(&sub, &["init", "-q", "-b", "main"]);
        std::fs::write(sub.join("src/lib.rs"), "pub fn s() {}\n").unwrap();
        git(&sub, &["add", "."]);
        git(&sub, &["commit", "-qm", "sub"]);
        git(t, &["add", "sub"]);
        git(t, &["commit", "-qm", "init"]);
        let to = out.path().join("tree");
        copy(t, &to).unwrap();
        assert_eq!(
            std::fs::read_to_string(to.join("sub/src/lib.rs"))
                .ok()
                .as_deref(),
            Some("pub fn s() {}\n")
        );
        assert!(
            !to.join("sub/.git").exists(),
            "a submodule's own git stays out"
        );
    }

    #[test]
    fn a_checkout_git_cannot_list_is_an_error_not_an_empty_copy() {
        let (top, out) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let err = copy(top.path(), &out.path().join("tree")).unwrap_err();
        assert!(err.contains("could not list"), "{err}");
    }
}
