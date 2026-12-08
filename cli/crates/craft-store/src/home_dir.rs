//! craft's own directory, `~/.craft`, made private to its user when craft is the one to make it
//! (realm @nick/craft, node #653): what it keeps — the run store, the reviewers' profiles, the
//! checkouts' copies the mutants run in — is the user's alone, and under Ubuntu's umask 002 a
//! plain `create_dir_all` would leave it open to the user's group. Every craft creator of a path
//! under it goes through [`create_dir_all`]; a `~/.craft` that already stands is left as it is.

use std::io::ErrorKind;
use std::path::{Component, Path, PathBuf};

/// The name of craft's own directory in the user's home.
const CRAFT: &str = ".craft";

/// Makes `path` and every directory missing above it, as [`std::fs::create_dir_all`] does, but
/// the user's `~/.craft` among them made with mode 0700 ([`craft_first`]).
///
/// # Errors
/// When a directory cannot be made.
pub fn create_dir_all(path: &Path) -> std::io::Result<()> {
    craft_first(path)?;
    std::fs::create_dir_all(path)
}

/// Makes the user's `~/.craft` — under the home the run store takes ([`crate::read::home`]) —
/// with mode 0700 when `path` is it or under it and it does not stand yet; the home itself as the
/// umask leaves it, none of craft's own. A `~/.craft` that stands is left as it is, and a `.craft`
/// anywhere else (a directory the user named) is made as any other.
///
/// # Errors
/// When it, or the home, cannot be made.
pub fn craft_first(path: &Path) -> std::io::Result<()> {
    craft_first_in(crate::read::home().as_deref(), path)
}

/// [`craft_first`] for the home `home`.
fn craft_first_in(home: Option<&Path>, path: &Path) -> std::io::Result<()> {
    // No directory to read a relative path from: it is taken as written.
    let cwd = std::env::current_dir().unwrap_or_default();
    craft_first_at(home, &cwd, path)
}

/// [`craft_first_in`] with a relative `path` read from `cwd`: `.craft/runs` named from the home
/// is its `~/.craft` too.
fn craft_first_at(home: Option<&Path>, cwd: &Path, path: &Path) -> std::io::Result<()> {
    let Some(home) = home else {
        return Ok(());
    };
    let path = &cwd.join(path);
    let craft = resolved(home).join(CRAFT);
    // Under it, or through it on the way out by `..`: `create_dir_all` makes each ancestor as
    // written, so one that reads as `~/.craft` makes it.
    let through = || {
        path.components().any(|c| c == Component::ParentDir)
            && path.ancestors().any(|a| resolved(a) == craft)
    };
    if !resolved(path).starts_with(&craft) && !through() {
        return Ok(());
    }
    std::fs::create_dir_all(home)?;
    match private_dir(&craft) {
        // It stands — a link, too, which `mkdir` does not follow —, and is left as it is.
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Ok(()),
        made => made,
    }
}

/// `path` with its longest part that stands resolved (links followed, `..` taken), the rest taken
/// as written, its `..` and `.` read lexically: one directory under any spelling — through a link
/// to the home, past one, or out of a directory not made yet — compares as one.
fn resolved(path: &Path) -> PathBuf {
    for above in path.ancestors() {
        if let Ok(mut real) = std::fs::canonicalize(above) {
            // `above` is an ancestor of `path`, so the prefix always strips.
            let rest = path.strip_prefix(above).unwrap_or(Path::new(""));
            for part in rest.components() {
                match part {
                    Component::ParentDir => drop(real.pop()),
                    Component::CurDir => {}
                    Component::Normal(_) | Component::RootDir | Component::Prefix(_) => {
                        real.push(part);
                    }
                }
            }
            return real;
        }
    }
    path.to_owned()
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
    use std::path::Path;

    use super::{craft_first_at, craft_first_in};

    fn mode(p: &Path) -> u32 {
        std::fs::metadata(p).unwrap().permissions().mode() & 0o777
    }

    /// [`super::create_dir_all`] for the home `home`.
    fn create_in(home: &Path, path: &Path) -> std::io::Result<()> {
        craft_first_in(Some(home), path)?;
        std::fs::create_dir_all(path)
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
    fn the_home_s_craft_directory_it_makes_is_private_and_the_rest_as_the_umask_leaves_them() {
        let home = tempfile::tempdir().unwrap();
        let runs = home.path().join(".craft/runs/cli/1");
        under_umask_002(|| create_in(home.path(), &runs)).unwrap();
        assert_eq!(mode(&home.path().join(".craft")), 0o700);
        assert_eq!(mode(&runs), 0o775, "below `.craft`, as before");
    }

    #[test]
    fn a_craft_directory_elsewhere_is_made_as_any_other() {
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("home");
        std::fs::create_dir(&home).unwrap();
        let named = top.path().join("project/.craft/runs");
        under_umask_002(|| create_in(&home, &named)).unwrap();
        assert_eq!(mode(&top.path().join("project/.craft")), 0o775);
        assert!(
            !home.join(".craft").exists(),
            "the home's is not made for it"
        );
        let dotted = top.path().join("project/x/../.craft/more");
        under_umask_002(|| create_in(&home, &dotted)).unwrap();
        assert!(
            !home.join(".craft").exists(),
            "nor for one elsewhere spelled through `..`"
        );
        let inner = home.join(".craft/runs/x/.craft/y");
        under_umask_002(|| create_in(&home, &inner)).unwrap();
        assert_eq!(mode(&home.join(".craft")), 0o700, "the home's own");
        assert_eq!(
            mode(&home.join(".craft/runs/x/.craft")),
            0o775,
            "one inside it"
        );
    }

    #[test]
    fn the_home_s_craft_directory_is_made_private_under_any_spelling_of_the_home() {
        let top = tempfile::tempdir().unwrap();
        let real = top.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let link = top.path().join("link");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        under_umask_002(|| create_in(&link, &real.join(".craft/runs"))).unwrap();
        assert_eq!(
            mode(&real.join(".craft")),
            0o700,
            "the home named through a link"
        );
        std::fs::remove_dir_all(real.join(".craft")).unwrap();
        under_umask_002(|| create_in(&real, &link.join(".craft/runs"))).unwrap();
        assert_eq!(
            mode(&real.join(".craft")),
            0o700,
            "the path named through a link"
        );
        std::fs::remove_dir_all(real.join(".craft")).unwrap();
        let dotted = real.join("sub/../.craft/runs");
        std::fs::create_dir(real.join("sub")).unwrap();
        under_umask_002(|| create_in(&real, &dotted)).unwrap();
        assert_eq!(mode(&real.join(".craft")), 0o700, "a path through `..`");
        std::fs::remove_dir_all(real.join(".craft")).unwrap();
        let unmade = real.join("missing/../.craft/runs");
        under_umask_002(|| create_in(&real, &unmade)).unwrap();
        assert_eq!(
            mode(&real.join(".craft")),
            0o700,
            "a path through `..` out of a directory not made yet"
        );
    }

    #[test]
    fn a_path_that_makes_the_home_s_craft_directory_on_its_way_out_makes_it_private() {
        let home = tempfile::tempdir().unwrap();
        let out = home.path().join(".craft/x/../../elsewhere");
        under_umask_002(|| create_in(home.path(), &out)).unwrap();
        assert_eq!(mode(&home.path().join(".craft")), 0o700);
    }

    #[test]
    fn a_relative_spelling_from_the_working_directory_makes_the_home_s_craft_directory_private() {
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("home");
        std::fs::create_dir(&home).unwrap();
        under_umask_002(|| craft_first_at(Some(&home), top.path(), Path::new("home/.craft/runs")))
            .unwrap();
        assert_eq!(mode(&home.join(".craft")), 0o700);
    }

    #[test]
    fn with_no_home_nothing_is_made_private() {
        let top = tempfile::tempdir().unwrap();
        let path = top.path().join("h/.craft/runs");
        under_umask_002(|| {
            craft_first_in(None, &path)?;
            std::fs::create_dir_all(&path)
        })
        .unwrap();
        assert_eq!(mode(&top.path().join("h/.craft")), 0o775);
    }

    #[test]
    fn a_craft_directory_that_stands_is_left_as_it_is() {
        let home = tempfile::tempdir().unwrap();
        let craft = home.path().join(".craft");
        std::fs::create_dir(&craft).unwrap();
        std::fs::set_permissions(&craft, std::fs::Permissions::from_mode(0o755)).unwrap();
        under_umask_002(|| create_in(home.path(), &craft.join("projects/x"))).unwrap();
        assert_eq!(mode(&craft), 0o755);
        under_umask_002(|| create_in(home.path(), &craft)).unwrap();
        assert_eq!(mode(&craft), 0o755, "the `.craft` itself, asked for again");
    }

    #[test]
    fn a_craft_directory_that_cannot_be_made_is_an_error() {
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("home");
        std::fs::create_dir(&home).unwrap();
        std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o500)).unwrap();
        let made = craft_first_in(Some(&home), &home.join(".craft/runs"));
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
    fn a_home_that_is_missing_too_is_made_with_its_craft_directory_private() {
        let top = tempfile::tempdir().unwrap();
        let home = top.path().join("home");
        under_umask_002(|| create_in(&home, &home.join(".craft"))).unwrap();
        assert_eq!(mode(&home), 0o775, "not craft's own");
        assert_eq!(mode(&home.join(".craft")), 0o700);
    }
}
