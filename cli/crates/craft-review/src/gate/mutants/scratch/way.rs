//! The way to the copies (realm @nick/craft, node #653): every directory from `/` down to their
//! root the user's own or root's, and writable by no one else — the user's private group, which
//! holds the user alone, aside; a sticky directory open to all, as a shared temp directory is, is
//! refused like any other, the sticky bit stopping no one making a `.cargo` there. A group is the
//! user's alone only when the system's lookup can say so whole: its account sources list every
//! account. And a directory its private group may write passes only when its POSIX ACL lets no
//! one else write it ([`acl`]): with an ACL the mode's group bits are its mask, which a named user
//! hides behind. The POSIX ACL needs no reading where the group bits show no write: its mask then
//! lets no entry write. An ACL no mode bit bounds is asked of every directory: on macOS its
//! extended ACL, read ([`extended`], realm @nick/craft, node #920); elsewhere an `NFSv4` ACL,
//! which refuses it.

use std::path::Path;

mod acl;
#[cfg(any(target_os = "macos", test))]
mod extended;

/// Makes `root` where it is missing, each directory it makes private to the user, then checks every
/// directory from `/` down to `root`, as written and as it resolves: none a link but on the way
/// to `root`, each the user's own or root's, and none writable by others than its owner, a sticky
/// one too. `Err` names the first that is not and how to close it; nothing is changed that this
/// user did not make. A group may write a directory only when it is the user's private group
/// ([`Me::group_is_private`]): Ubuntu's users have one each, under umask 002.
pub(in crate::gate::mutants) fn ready(root: &Path) -> Result<(), String> {
    let at = |p: &Path, e: std::io::Error| format!("{}: {e}", p.display());
    private_root(root).map_err(|e| at(root, e))?;
    if std::fs::symlink_metadata(root)
        .map_err(|e| at(root, e))?
        .is_symlink()
    {
        return Err(format!("{} is a link, not a directory", root.display()));
    }
    let real = std::fs::canonicalize(root).map_err(|e| at(root, e))?;
    let me = Me::now();
    for dir in root.ancestors().chain(real.ancestors()) {
        let meta = std::fs::symlink_metadata(dir).map_err(|e| at(dir, e))?;
        if meta.is_symlink() {
            // Its own entry is its parent's, checked in turn; where it leads, along `real`.
            continue;
        }
        if let Some(why) = unsafe_dir(dir, &meta, &me) {
            return Err(why);
        }
    }
    Ok(())
}

#[cfg(unix)]
fn private_root(root: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(root)
}

#[cfg(not(unix))]
fn private_root(root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(root)
}

#[cfg(unix)]
fn unsafe_dir(dir: &Path, meta: &std::fs::Metadata, me: &Me) -> Option<String> {
    use std::os::unix::fs::MetadataExt;
    let private = |gid| me.group_is_private(gid);
    let acl = || acl::other_writer(&acl::read(dir), me.uid);
    let unbounded = || unbounded(dir, me.uid);
    judge_dir(
        meta.is_dir(),
        (meta.uid(), meta.gid()),
        meta.mode(),
        me.uid,
        (&private, &acl, &unbounded),
    )
    .map(|why| {
        if why == SHARED {
            return format!("{} {why}", dir.display());
        }
        format!(
            "{} {why}, so another user could replace the copy or plant a cargo config above it",
            dir.display()
        )
        .replace("{dir}", &dir.display().to_string())
    })
}

/// What an ACL no mode bit bounds says against `dir` for the user `me`: macOS's extended ACL,
/// read ([`extended`]).
#[cfg(target_os = "macos")]
fn unbounded(dir: &Path, me: u32) -> Option<String> {
    extended::judge(extended::read(dir), me)
}

/// Elsewhere an `NFSv4` ACL, only asked for ([`acl::nfs4_of`]); a host that cannot ask refuses.
#[cfg(all(unix, not(target_os = "macos")))]
fn unbounded(dir: &Path, _me: u32) -> Option<String> {
    acl::nfs4_of(dir)
}

/// The mutants run only on Unix hosts ([`super::super::launch`]).
#[cfg(not(unix))]
fn unsafe_dir(dir: &Path, meta: &std::fs::Metadata, _me: &Me) -> Option<String> {
    (!meta.is_dir()).then(|| format!("{} is no directory", dir.display()))
}

/// What is said of a sticky directory open to all, whole: why, and the way out.
const SHARED: &str = "lets every account create entries, so a `.cargo/config.toml` planted there would be read: keep HOME, `~/.craft` and the run directory off a shared temp directory";

/// What one reading says against a directory, over `{dir}`; none when nothing.
type Said<'a> = &'a dyn Fn() -> Option<String>;

/// What is wrong with a directory owned by `(uid, gid)` of `mode` on the copies' way, for the
/// user `me`, a group it may write passing only when `private` says it is the user's own and its
/// ACL, read by `acl` then alone (the mode's group bits are an ACL's mask), lets no one else write
/// it; and none whose ACL no mode bit bounds — macOS's extended one, an `NFSv4` one — lets
/// another write it, which `unbounded` asks of every one. The fix it names spells the directory
/// as `{dir}`.
fn judge_dir(
    is_dir: bool,
    (uid, gid): (u32, u32),
    mode: u32,
    me: u32,
    (private, acl, unbounded): (&dyn Fn(u32) -> bool, Said<'_>, Said<'_>),
) -> Option<String> {
    if !is_dir {
        return Some("is no directory".into());
    }
    if uid != me && uid != 0 {
        return Some(format!(
            "belongs to another user (uid {uid}): the copies' way must be the user's own or root's"
        ));
    }
    if let Some(why) = unbounded() {
        return Some(why);
    }
    // Sticky and open to all, as a shared temp directory is: the sticky bit stops no one making
    // an entry, a `.cargo` among them; one only a group may write is judged by that group, below.
    if mode & 0o1002 == 0o1002 {
        return Some(SHARED.into());
    }
    let group_writes = mode & 0o020 != 0;
    let group = group_writes && !private(gid);
    if group_writes && !group {
        // The private group's pass alone accepts it: only if its ACL lets no one else write.
        if let Some(why) = acl() {
            return Some(why);
        }
    }
    let open = match (group, mode & 0o002 != 0) {
        (true, true) => ("its group and others", "go"),
        (true, false) => ("its group", "g"),
        (false, true) => ("others", "o"),
        (false, false) => return None,
    };
    Some(format!(
        "is writable by {} (run `chmod {}-w {{dir}}` to close it)",
        open.0, open.1
    ))
}

/// What the system says of a group: its listed members, and the accounts whose primary group it
/// is.
#[derive(Debug, Clone, Default)]
pub(super) struct GroupFacts {
    pub members: Vec<String>,
    pub primaries: Vec<String>,
}

/// The user the copies are made for, and what decides whether a group is theirs alone.
pub(super) struct Me {
    pub uid: u32,
    /// Their account's name and primary group, none when the system could not tell them.
    pub account: Option<(String, u32)>,
    /// What the system says of a group; none when it cannot say all of it.
    pub lookup: Box<dyn Fn(u32) -> Option<GroupFacts>>,
    seen: std::cell::OnceCell<bool>,
}

impl Me {
    pub(super) fn new(
        uid: u32,
        account: Option<(String, u32)>,
        lookup: Box<dyn Fn(u32) -> Option<GroupFacts>>,
    ) -> Self {
        Self {
            uid,
            account,
            lookup,
            seen: std::cell::OnceCell::new(),
        }
    }

    /// This process's user, as the system's user and group lookup tells them.
    #[cfg(unix)]
    pub(in crate::gate::mutants) fn now() -> Self {
        let uid = nix::unistd::geteuid();
        let account = nix::unistd::User::from_uid(uid)
            .ok()
            .flatten()
            .map(|u| (u.name, u.gid.as_raw()));
        Self::new(uid.as_raw(), account, Box::new(group_facts))
    }

    #[cfg(not(unix))]
    pub(in crate::gate::mutants) fn now() -> Self {
        Self::new(0, None, Box::new(|_| None))
    }

    /// Whether group `gid` is the user's private group: their primary group, listing no member but
    /// them, and no other account's primary group. Looked up once; a lookup that fails or cannot
    /// say all of it is no.
    pub(super) fn group_is_private(&self, gid: u32) -> bool {
        let Some((name, primary)) = &self.account else {
            return false;
        };
        if gid != *primary {
            return false;
        }
        *self.seen.get_or_init(|| {
            (self.lookup)(gid).is_some_and(|f| {
                f.members.iter().all(|m| m == name)
                    && f.primaries.iter().all(|p| p == name)
                    && f.primaries.contains(name)
            })
        })
    }
}

/// What the system's group and account databases say of group `gid`: its members through
/// `getgrgid`, the accounts whose primary group it is through `getent passwd`, which walks the
/// same databases (NSS) without a non-reentrant `getpwent` in this process. None when either
/// cannot answer whole — a source that does not list every account (SSSD, LDAP, NIS) among
/// them ([`lists_every_account`]). Linux's alone: macOS names a group's members through Directory
/// Services, which neither `nsswitch` nor `getent` reads, and its users share `staff`, so no
/// group is told private there (realm @nick/craft, node #920).
#[cfg(unix)]
fn group_facts(gid: u32) -> Option<GroupFacts> {
    group_facts_on(cfg!(target_os = "linux"), gid)
}

/// [`group_facts`] on a host that is Linux or not: elsewhere none.
#[cfg(unix)]
fn group_facts_on(linux: bool, gid: u32) -> Option<GroupFacts> {
    if !linux {
        return None;
    }
    group_facts_under(
        &nss_text(std::fs::read_to_string("/etc/nsswitch.conf"))?,
        gid,
    )
}

/// The text of `nsswitch.conf` as `read` gave it: none of it when there is no such file, every
/// lookup then reading the local files; none at all when it is there but cannot be read.
fn nss_text(read: std::io::Result<String>) -> Option<String> {
    match read {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(String::new()),
        Err(_) => None,
    }
}

/// [`group_facts`] under the account sources `nsswitch` names.
#[cfg(unix)]
fn group_facts_under(nsswitch: &str, gid: u32) -> Option<GroupFacts> {
    if !lists_every_account(nsswitch) {
        return None;
    }
    let group = nix::unistd::Group::from_gid(nix::unistd::Gid::from_raw(gid)).ok()??;
    let out = std::process::Command::new("getent")
        .arg("passwd")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    Some(GroupFacts {
        members: group.mem,
        primaries: primaries_of(&String::from_utf8(out.stdout).ok()?, gid)?,
    })
}

/// The sources an account or group lookup may name, each of which lists every entry it holds: the
/// local files, and systemd's own users.
const WHOLE: [&str; 2] = ["files", "systemd"];

/// Whether the `passwd`, `group` and `initgroups` databases `nsswitch` names read only sources that list every
/// account: another (`sss`, `ldap`, `nis`, `compat`) may hold an account it does not list, which
/// may share the user's group unseen. A database it does not name reads the local files.
fn lists_every_account(nsswitch: &str) -> bool {
    nsswitch.lines().all(|line| {
        let line = line.split('#').next().unwrap_or("");
        let Some((db, sources)) = line.split_once(':') else {
            return true;
        };
        if !matches!(db.trim(), "passwd" | "group" | "initgroups") {
            return true;
        }
        sources
            .split_whitespace()
            .filter(|s| !s.starts_with('['))
            .all(|s| WHOLE.contains(&s))
    })
}

/// The accounts in `passwd` (as `getent passwd` prints it) whose primary group is `gid`; none when
/// a line does not read.
fn primaries_of(passwd: &str, gid: u32) -> Option<Vec<String>> {
    let mut primaries = Vec::new();
    for line in passwd.lines() {
        let mut fields = line.split(':');
        let (name, primary) = (fields.next()?, fields.nth(2)?);
        if primary.parse::<u32>().ok()? == gid {
            primaries.push(name.to_owned());
        }
    }
    Some(primaries)
}

#[cfg(test)]
mod tests;
