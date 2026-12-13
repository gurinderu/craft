//! Whether this user may trust a cached copy of craft's package: its real place is its way from
//! the cache, no symbolic link below the cache; every file and directory in it,
//! and the generation's own `package.json`, links resolved, lies within the copy, is owned by this
//! user and writable by no other; every directory above it is this user's or root's and writable by
//! no other, a root-owned sticky one (`/tmp`) aside. A group's write bit counts as no other's only
//! for this user's private group — named as the user, with no other member, as Debian and Ubuntu
//! give each user under umask 002 (realm @nick/craft, node #953).

#![cfg_attr(not(unix), allow(dead_code))]

use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

/// The largest manifest read: a package's own are a few hundred bytes.
const MANIFEST_MAX: u64 = 64 * 1024;
/// The most entries a copy may hold: craft's package holds some hundreds.
pub(super) const ENTRIES_MAX: usize = 20_000;

/// The JSON of the regular file `path`, read up to [`MANIFEST_MAX`]; `None` for anything else.
pub(super) fn manifest(path: &Path) -> Option<Value> {
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut text = String::new();
    std::fs::File::open(path)
        .ok()?
        .take(MANIFEST_MAX)
        .read_to_string(&mut text)
        .ok()?;
    serde_json::from_str(&text).ok()
}

/// The plugin root of `package`, fetched into `generation`, when this user may trust it and its real
/// place is `expected`, the way to it with no link below the cache; else why.
#[cfg(unix)]
pub(super) fn trusted(
    generation: &Path,
    package: &Path,
    expected: &Path,
) -> Result<PathBuf, String> {
    let uid = nix::unistd::geteuid().as_raw();
    trusted_by(
        (generation, package, expected),
        Who {
            uid,
            private: private_gid(uid),
        },
    )
}

/// No owner to check off Unix: no copy is taken.
#[cfg(not(unix))]
pub(super) fn trusted(
    _generation: &Path,
    _package: &Path,
    _expected: &Path,
) -> Result<PathBuf, String> {
    Err("its owner cannot be checked on this system".into())
}

/// The user a copy must be trusted by: their id, and their private group's when they have one.
#[derive(Clone, Copy)]
pub(super) struct Who {
    pub(super) uid: u32,
    pub(super) private: Option<u32>,
}

/// The id of `uid`'s private group: their primary group, named as they are, with no other member
/// — none listed in it, and no other user in the password file whose primary group it is.
#[cfg(unix)]
pub(super) fn private_gid(uid: u32) -> Option<u32> {
    use nix::unistd::{Group, Uid, User};
    let user = User::from_uid(Uid::from_raw(uid)).ok()??;
    let group = Group::from_gid(user.gid).ok()??;
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    let gid = user.gid.as_raw();
    private(
        Named {
            uid,
            name: &user.name,
            gid,
        },
        (&group.name, &group.mem),
        &passwd,
    )
    .then_some(gid)
}

/// A user by their id, name and primary group.
#[derive(Clone, Copy)]
pub(super) struct Named<'a> {
    pub(super) uid: u32,
    pub(super) name: &'a str,
    pub(super) gid: u32,
}

/// Whether `user`'s primary group, named `group` with the `members` it lists, is theirs alone given
/// the password file's text `passwd`: named as they are, listing no one else, and the primary group
/// of no other user there.
pub(super) fn private(user: Named<'_>, (group, members): (&str, &[String]), passwd: &str) -> bool {
    let shared = passwd.lines().any(|l| {
        let mut f = l.split(':').skip(2);
        let (u, g) = (
            f.next().and_then(|u| u.parse::<u32>().ok()),
            f.next().and_then(|g| g.parse::<u32>().ok()),
        );
        u.is_some_and(|u| u != user.uid) && g == Some(user.gid)
    });
    group == user.name && members.iter().all(|m| m == user.name) && !shared
}

/// Whether a group's write bit in `mode` lets no other user write: none, or `who`'s private group.
fn group_shut(group: u32, mode: u32, who: Who) -> bool {
    mode & 0o020 == 0 || who.private == Some(group)
}

/// Whether an entry with `owner`, `group` and `mode` is `who`'s alone.
pub(super) fn mine(owner: u32, group: u32, mode: u32, who: Who) -> bool {
    owner == who.uid && mode & 0o002 == 0 && group_shut(group, mode, who)
}

/// Whether a directory above the copy with `owner`, `group` and `mode` keeps others from replacing
/// what lies under it: `who`'s or root's and writable by no other, or root's and sticky.
pub(super) fn safe_above(owner: u32, group: u32, mode: u32, who: Who) -> bool {
    let sticky = owner == 0 && mode & 0o1000 != 0;
    (owner == who.uid || owner == 0)
        && (mode & 0o002 == 0 || sticky)
        && (group_shut(group, mode, who) || sticky)
}

/// [`trusted`] for `who`.
#[cfg(unix)]
pub(super) fn trusted_by(
    (generation, package, expected): (&Path, &Path, &Path),
    who: Who,
) -> Result<PathBuf, String> {
    use std::os::unix::fs::MetadataExt;
    let meta = |p: &Path| std::fs::metadata(p).map(|m| (m.uid(), m.gid(), m.mode()));
    let real = package
        .canonicalize()
        .map_err(|e| format!("it cannot be read: {e}"))?;
    if real != expected {
        return Err(format!(
            "a symbolic link on its way leads to {}",
            real.display()
        ));
    }
    let above = real
        .ancestors()
        .skip(1)
        .find(|a| !meta(a).is_ok_and(|(o, g, m)| safe_above(o, g, m, who)));
    if let Some(a) = above {
        return Err(format!(
            "{} above it may be written by another user",
            a.display()
        ));
    }
    let own = |p: &Path| meta(p).is_ok_and(|(o, g, m)| mine(o, g, m, who));
    let source = generation.join("package.json");
    if !own(&source)
        || !source
            .canonicalize()
            .is_ok_and(|s| s.parent() == real.ancestors().nth(2))
    {
        return Err(format!(
            "{} may be written by another user",
            source.display()
        ));
    }
    for needed in [
        "skills",
        "integrations/claude-code/.claude-plugin/plugin.json",
    ] {
        if !real.join(needed).exists() {
            return Err(format!("it has no {needed}"));
        }
    }
    let mut seen = 0;
    walk(&real, &real, &own, &mut seen)?;
    Ok(real.join("integrations/claude-code"))
}

/// Every entry under `dir`, links resolved, within `real` and `own`, depth first; else the first
/// that is not.
#[cfg(unix)]
fn walk(
    dir: &Path,
    real: &Path,
    own: &dyn Fn(&Path) -> bool,
    seen: &mut usize,
) -> Result<(), String> {
    if !own(dir) {
        return Err(format!("{} may be written by another user", dir.display()));
    }
    let entries =
        std::fs::read_dir(dir).map_err(|e| format!("{} cannot be read: {e}", dir.display()))?;
    for entry in entries {
        *seen += 1;
        if *seen > ENTRIES_MAX {
            return Err(format!("it holds over {ENTRIES_MAX} entries"));
        }
        let path = entry.map_err(|e| e.to_string())?.path();
        let to = path
            .canonicalize()
            .map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
        if !to.starts_with(real) {
            return Err(format!("{} leads out of it", path.display()));
        }
        let linked = std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink());
        if to.is_dir() && !linked {
            walk(&to, real, own, seen)?;
        } else if !own(&to) {
            return Err(format!("{} may be written by another user", to.display()));
        }
    }
    Ok(())
}
