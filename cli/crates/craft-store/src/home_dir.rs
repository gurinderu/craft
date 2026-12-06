//! craft's own directory, `~/.craft`, made private to its user when craft is the one to make it
//! (realm @nick/craft, node #653): what it keeps — the run store, the reviewers' profiles, the
//! checkouts' copies the mutants run in — is the user's alone, and under Ubuntu's umask 002 a
//! plain `create_dir_all` would leave it open to the user's group. Every craft creator of a path
//! under it goes through [`create_dir_all`]; a `~/.craft` that already stands is left as it is.

use std::ffi::OsStr;
use std::io::ErrorKind;
use std::path::Path;

/// The name of craft's own directory, wherever the home is.
const CRAFT: &str = ".craft";

/// Makes `path` and every directory missing above it, as [`std::fs::create_dir_all`] does, but a
/// `.craft` among them made with mode 0700 ([`craft_first`]).
///
/// # Errors
/// When a directory cannot be made.
pub fn create_dir_all(path: &Path) -> std::io::Result<()> {
    craft_first(path)?;
    std::fs::create_dir_all(path)
}

/// Makes the `.craft` directory `path` is in, or is, with mode 0700 when it does not stand yet —
/// the directories above it as the umask leaves them, none of craft's own — and leaves one that
/// stands as it is. Nothing when `path` is in no `.craft`.
///
/// # Errors
/// When it, or a directory above it, cannot be made.
pub fn craft_first(path: &Path) -> std::io::Result<()> {
    let Some(craft) = path
        .ancestors()
        .find(|a| a.file_name() == Some(OsStr::new(CRAFT)))
    else {
        return Ok(());
    };
    if let Some(above) = craft.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(above)?;
    }
    match private_dir(craft) {
        // It stands — a link, too, which `mkdir` does not follow —, and is left as it is.
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
        made => made,
    }
}

#[cfg(unix)]
fn private_dir(at: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new().mode(0o700).create(at)
}

#[cfg(not(unix))]
fn private_dir(at: &Path) -> std::io::Result<()> {
    std::fs::create_dir(at)
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::create_dir_all;

    fn mode(p: &std::path::Path) -> u32 {
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    /// Runs `f` under umask 002, as Ubuntu gives its users: one at a time, the umask being the
    /// process's, which a test restoring it would otherwise change under another.
    fn under_umask_002<T>(f: impl FnOnce() -> T) -> T {
        use nix::sys::stat::{Mode, umask};
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _held = ONE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let was = umask(Mode::from_bits_truncate(0o002));
        let out = f();
        umask(was);
        out
    }

    #[test]
    fn a_craft_directory_it_makes_is_private_and_the_rest_as_the_umask_leaves_them() {
        let home = tempfile::tempdir().unwrap();
        let runs = home.path().join(".craft/runs/cli/1");
        under_umask_002(|| create_dir_all(&runs)).unwrap();
        assert_eq!(mode(&home.path().join(".craft")), 0o700);
        assert_eq!(mode(&runs), 0o775, "below `.craft`, as before");
    }

    #[test]
    fn a_craft_directory_that_stands_is_left_as_it_is() {
        let home = tempfile::tempdir().unwrap();
        let craft = home.path().join(".craft");
        std::fs::create_dir(&craft).unwrap();
        std::fs::set_permissions(&craft, std::fs::Permissions::from_mode(0o755)).unwrap();
        under_umask_002(|| create_dir_all(&craft.join("projects/x"))).unwrap();
        assert_eq!(mode(&craft), 0o755);
        under_umask_002(|| create_dir_all(&craft)).unwrap();
        assert_eq!(mode(&craft), 0o755, "the `.craft` itself, asked for again");
    }

    #[test]
    fn a_craft_directory_that_cannot_be_made_is_an_error() {
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("home");
        std::fs::create_dir(&home).unwrap();
        std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o500)).unwrap();
        let made = super::craft_first(&home.join(".craft/runs"));
        std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).unwrap();
        if home.join(".craft").exists() {
            // Written to the process's stderr, which a passing test's output keeps.
            drop(std::io::Write::write_all(
                &mut std::io::stderr(),
                b"skipped: this user writes where no one may\n",
            ));
            return;
        }
        assert_eq!(
            made.unwrap_err().kind(),
            std::io::ErrorKind::PermissionDenied
        );
    }

    #[test]
    fn a_path_in_no_craft_directory_is_made_as_before() {
        let top = tempfile::tempdir().unwrap();
        let store = top.path().join("store/runs");
        under_umask_002(|| create_dir_all(&store)).unwrap();
        assert_eq!(mode(&top.path().join("store")), 0o775);
    }

    #[test]
    fn a_home_that_is_missing_too_is_made_with_its_craft_directory_private() {
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("home");
        under_umask_002(|| create_dir_all(&home.join(".craft"))).unwrap();
        assert_eq!(mode(&home), 0o775, "not craft's own");
        assert_eq!(mode(&home.join(".craft")), 0o700);
    }
}
