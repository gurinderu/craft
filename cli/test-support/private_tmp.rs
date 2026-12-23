//! A temporary directory on a way no other account may write. The review's mutants refuse a copy,
//! a probe or a run directory under a shared temp directory, `/tmp` among them (realm @nick/craft,
//! node #653), so a test whose directories they check makes them here: under the build's own
//! target directory, in `private-tmp`, mode 0700. One file for the whole workspace, included by
//! `#[path]` as `exe.rs` is.

use std::path::{Path, PathBuf};

/// The root the directories are made in: `private-tmp` under `CARGO_TARGET_TMPDIR` for an
/// integration test, else under the target directory the test binary sits in
/// (`<target>/<profile>/deps/<binary>` or `<target>/<profile>/build/<pkg>/<hash>/out/<binary>`);
/// made private to its user.
///
/// # Errors
/// When the test binary sits in no recognised Cargo target layout, or the root cannot be made.
pub fn root() -> std::io::Result<PathBuf> {
    let base = match option_env!("CARGO_TARGET_TMPDIR") {
        Some(dir) => PathBuf::from(dir),
        None => target_of_this_binary()?,
    };
    let root = base.join("private-tmp");
    make_private(&root)?;
    Ok(root)
}

fn target_of_this_binary() -> std::io::Result<PathBuf> {
    let exe = std::env::current_exe()?;
    target_of_binary(&exe).ok_or_else(|| {
        std::io::Error::other(
            "the test binary sits in no <target>/<profile>/deps or <target>/<profile>/build/<pkg>/<hash>/out",
        )
    })
}

fn target_of_binary(exe: &Path) -> Option<PathBuf> {
    let dir = exe.parent()?;
    let anchor = if dir.file_name().is_some_and(|n| n == "deps") {
        dir
    } else if dir.file_name().is_some_and(|n| n == "out") {
        dir.parent()?
            .parent()?
            .parent()
            .filter(|a| a.file_name().is_some_and(|n| n == "build"))?
    } else {
        return None;
    };
    anchor.parent()?.parent().map(Path::to_path_buf)
}

#[cfg(unix)]
fn make_private(root: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(root)?;
    std::fs::set_permissions(root, std::fs::Permissions::from_mode(0o700))
}

#[cfg(not(unix))]
fn make_private(root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(root)
}

/// A fresh temporary directory under [`root`], removed when it is dropped.
///
/// # Errors
/// When it cannot be made.
pub fn tempdir() -> std::io::Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix("craft-")
        .tempdir_in(root()?)
}

#[cfg(test)]
mod tests {
    use super::target_of_binary;
    use std::path::{Path, PathBuf};

    #[test]
    fn target_dir_is_found_under_both_cargo_layouts() {
        assert_eq!(
            target_of_binary(Path::new("/w/cli/target/debug/deps/craft_review-abc")),
            Some(PathBuf::from("/w/cli/target"))
        );
        assert_eq!(
            target_of_binary(Path::new(
                "/w/cli/target/debug/build/craft-review/d4d03559/out/craft_review-d4d03559"
            )),
            Some(PathBuf::from("/w/cli/target"))
        );
        assert_eq!(target_of_binary(Path::new("/tmp/other/bin")), None);
    }
}
