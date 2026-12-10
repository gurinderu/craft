//! The copies' directory: named for their maker, removed by the next worker once that maker is
//! gone from this host and namespace, left and named otherwise, and removed by their own worker as
//! it unwinds (realm @nick/craft, node #653).
#![cfg(unix)]

use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};

use super::{Scratch, home_root, make, make_named, others_note, path, ready, remains_note, sweep};

/// The identity of a process that ran and is gone, and its id.
pub(super) fn gone_maker() -> (u32, String) {
    let mut child = std::process::Command::new("sleep")
        .arg("30")
        .spawn()
        .unwrap();
    let pid = child.id();
    let who = craft_store::process_identity::query(pid).unwrap().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    (pid, who)
}

/// This process's PID namespace, as a copy's name records it.
pub(super) fn own_ns() -> String {
    let link = std::fs::read_link("/proc/self/ns/pid").unwrap();
    let link = link.to_str().unwrap();
    let ino = link.strip_prefix("pid:[").and_then(|l| l.strip_suffix(']'));
    ino.unwrap().to_owned()
}

pub(super) fn copy(root: &Path, pid: u32, who: &str, ns: &str) -> PathBuf {
    root.join(format!("craft-mutants-{pid}-{who}-{ns}-0"))
}

pub(super) fn read(p: &Path) -> Option<String> {
    std::fs::read_to_string(p).ok()
}

/// A temporary directory only its user may write, whatever the umask.
pub(super) fn private_dir() -> tempfile::TempDir {
    let dir = crate::gate::tests::private_tmp::tempdir().unwrap();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

pub(super) fn mode(p: &Path) -> u32 {
    std::fs::symlink_metadata(p).unwrap().permissions().mode() & 0o7777
}

#[test]
fn a_copy_whose_maker_is_gone_from_here_is_swept_and_any_other_kept() {
    let root = crate::gate::tests::private_tmp::tempdir().unwrap();
    let r = root.path();
    let (pid, who) = gone_maker();
    let ns = own_ns();
    let (boot, _) = who.rsplit_once('_').unwrap();
    let dead = copy(r, pid, &who, &ns);
    let live = path(r);
    // This process's id with an identity it does not have: an earlier process's.
    let reused = copy(
        r,
        std::process::id(),
        &format!("{boot}_ffffffffffffffff"),
        &ns,
    );
    let unknown = copy(r, pid, "unknown", &ns);
    let no_ns = copy(r, pid, &who, "unknown");
    let other_ns = copy(r, pid, &who, &format!("{ns}9"));
    let other_boot = copy(
        r,
        pid,
        "v1_00000000000000000000000000000000_0000000000000001",
        &ns,
    );
    let other = r.join("someone-else");
    let all = [
        &dead,
        &live,
        &reused,
        &unknown,
        &no_ns,
        &other_ns,
        &other_boot,
        &other,
    ];
    for d in all {
        std::fs::create_dir_all(d.join("cli/target")).unwrap();
    }
    // Private as a worker makes it: its maker's mode does not keep the sweep out.
    std::fs::set_permissions(&dead, std::fs::Permissions::from_mode(0o700)).unwrap();
    let left = sweep(r).unjudged;
    assert!(!dead.exists(), "its maker is gone");
    assert!(!reused.exists(), "another process took its maker's id");
    assert!(live.exists(), "its maker is this process");
    for kept in [&unknown, &no_ns, &other_ns, &other_boot, &other] {
        assert!(kept.exists(), "{}", kept.display());
    }
    let mut unjudged = vec![other_boot, no_ns, other_ns, unknown];
    unjudged.sort();
    assert_eq!(left, unjudged, "every copy left unjudged is returned");
}

#[test]
fn a_copy_is_named_for_this_process_its_namespace_and_each_name_is_new() {
    let root = crate::gate::tests::private_tmp::tempdir().unwrap();
    let (a, b) = (path(root.path()), path(root.path()));
    assert_ne!(a, b);
    let name = a.file_name().unwrap().to_str().unwrap().to_owned();
    let who = craft_store::process_identity::query(std::process::id())
        .unwrap()
        .unwrap();
    let start = format!("craft-mutants-{}-{who}-{}-", std::process::id(), own_ns());
    assert!(name.starts_with(&start), "{name}");
    assert!(!super::unjudgeable(&a));
}

#[test]
fn the_copy_is_removed_even_when_the_worker_panics() {
    let out = crate::gate::tests::private_tmp::tempdir().unwrap();
    let to = out.path().join("tree");
    std::fs::create_dir_all(to.join("a")).unwrap();
    let held = to.clone();
    let caught = std::panic::catch_unwind(move || {
        let _scratch = Scratch(held);
        panic!("the worker broke");
    });
    assert!(caught.is_err());
    assert!(!to.exists());
}

/// Set in the child [`the_copy_s_directory_is_private_to_its_user_whatever_the_umask`] runs itself
/// in.
const UMASK_CHILD: &str = "CRAFT_TEST_UMASK_CHILD";

/// Under umask 0 in a child process of its own: the umask is the process's, and a directory any
/// other test makes meanwhile — a temporary directory takes `0777` less the umask — would be left
/// open to every account, which the way's check then refuses (the shared-temp-directory test of
/// [`super::way`] among them).
#[test]
fn the_copy_s_directory_is_private_to_its_user_whatever_the_umask() {
    if std::env::var_os(UMASK_CHILD).is_some() {
        private_under_umask_zero();
        return;
    }
    let name = format!(
        "{}::the_copy_s_directory_is_private_to_its_user_whatever_the_umask",
        module_path!().split_once("::").map_or("", |(_, rest)| rest)
    );
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &name, "--test-threads=1"])
        .env(UMASK_CHILD, "1")
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        out.status.success(),
        "{said}{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(said.contains("1 passed"), "the child ran it: {said}");
}

fn private_under_umask_zero() {
    use nix::sys::stat::{Mode, umask};
    let home = private_dir();
    let root = home_root(home.path());
    assert_eq!(root, home.path().join(".craft/scratch/mutants"));
    umask(Mode::empty());
    let made = ready(&root)
        .map_err(std::io::Error::other)
        .and_then(|()| make(&root, |_| Ok(())))
        .unwrap();
    assert_eq!(
        mode(&made.0),
        0o700,
        "no other user may list or read the copy"
    );
    for d in [".craft", ".craft/scratch", ".craft/scratch/mutants"] {
        assert_eq!(mode(&home.path().join(d)), 0o700, "{d}");
    }
}

#[test]
fn a_way_to_the_copies_another_could_write_or_replace_is_refused_and_left_as_it_is() {
    let home = private_dir();
    let root = home_root(home.path());
    let craft = home.path().join(".craft");
    std::fs::create_dir_all(&root).unwrap();
    for d in [&craft, &craft.join("scratch"), &root] {
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    ready(&root).expect("a way the user alone may write");
    // Open to every user, whatever the group: refused on any host. A group-writable one is
    // judged by the group lookup (`way::tests`, and the next test over this host's own).
    std::fs::set_permissions(&craft, std::fs::Permissions::from_mode(0o757)).unwrap();
    let err = ready(&root).unwrap_err();
    assert!(
        err.contains(&format!("chmod o-w {}", craft.display())),
        "`.craft` open to others is refused with its fix: {err}"
    );
    assert_eq!(mode(&craft), 0o757, "another's way is not changed");
    std::fs::set_permissions(&craft, std::fs::Permissions::from_mode(0o700)).unwrap();
    let scratch = craft.join("scratch");
    std::fs::set_permissions(&scratch, std::fs::Permissions::from_mode(0o757)).unwrap();
    let err = ready(&root).unwrap_err();
    assert!(err.contains(&scratch.display().to_string()), "{err}");
    std::fs::set_permissions(&scratch, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::fs::remove_dir(&root).unwrap();
    let elsewhere = crate::gate::tests::private_tmp::tempdir().unwrap();
    symlink(elsewhere.path(), &root).unwrap();
    let err = ready(&root).unwrap_err();
    assert!(err.contains("is a link"), "{err}");
}

#[test]
fn a_directory_above_the_copies_is_checked_however_far_up_and_through_a_link() {
    let top = private_dir();
    let open = top.path().join("open");
    let root = open.join("deep/er/root");
    std::os::unix::fs::DirBuilderExt::mode(std::fs::DirBuilder::new().recursive(true), 0o700)
        .create(&root)
        .unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o757)).unwrap();
    let err = ready(&root).unwrap_err();
    assert!(
        err.contains(&format!("chmod o-w {}", open.display())),
        "{err}"
    );
    // The same way reached through a link the user's own directory holds.
    let via = top.path().join("via");
    symlink(open.join("deep"), &via).unwrap();
    let err = ready(&via.join("er/root")).unwrap_err();
    assert!(err.contains(&open.display().to_string()), "{err}");
}

#[test]
fn a_name_where_anything_stands_is_never_taken_over_nor_removed() {
    let root = crate::gate::tests::private_tmp::tempdir().unwrap();
    let r = root.path();
    let (open, link, free) = (r.join("open"), r.join("link"), r.join("free"));
    std::fs::create_dir(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o777)).unwrap();
    std::fs::write(open.join("theirs"), "kept").unwrap();
    let elsewhere = crate::gate::tests::private_tmp::tempdir().unwrap();
    symlink(elsewhere.path(), &link).unwrap();
    let names = [open.clone(), link.clone(), free.clone()];
    let made = make_named(names.into_iter(), |_| Ok(())).unwrap();
    assert_eq!(made.0, free);
    drop(made);
    assert!(!free.exists(), "its own is removed");
    assert_eq!(
        mode(&open),
        0o777,
        "another's directory is not made private"
    );
    assert!(open.join("theirs").exists(), "nor emptied");
    assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
    let err = make_named([open.clone(), link].into_iter(), |_| Ok(()))
        .err()
        .unwrap();
    assert_eq!(err.kind(), std::io::ErrorKind::AlreadyExists, "{err}");
    assert!(
        open.join("theirs").exists(),
        "a refused name is left as it is"
    );
    let err = make_named([r.join("missing/x")].into_iter(), |_| Ok(()))
        .err()
        .unwrap();
    assert_eq!(
        err.kind(),
        std::io::ErrorKind::NotFound,
        "only a taken name is passed over: {err}"
    );
}

#[test]
fn each_name_is_told_before_it_is_made_and_one_not_told_is_not_made() {
    let root = crate::gate::tests::private_tmp::tempdir().unwrap();
    let r = root.path();
    let mut told = Vec::new();
    let made = make_named([r.join("a")].into_iter(), |at| {
        told.push((at.to_owned(), at.exists()));
        Ok(())
    })
    .unwrap();
    assert_eq!(told, vec![(r.join("a"), false)], "told before the mkdir");
    drop(made);
    let err = make_named([r.join("b")].into_iter(), |_| {
        Err(std::io::Error::other("could not record"))
    })
    .err()
    .unwrap();
    assert!(err.to_string().contains("could not record"), "{err}");
    assert!(!r.join("b").exists(), "nothing made that was not recorded");
}

#[test]
fn the_sweep_removes_a_planted_link_and_never_what_it_points_at() {
    let (root, elsewhere) = (
        crate::gate::tests::private_tmp::tempdir().unwrap(),
        crate::gate::tests::private_tmp::tempdir().unwrap(),
    );
    let (r, e) = (root.path(), elsewhere.path());
    let (pid, who) = gone_maker();
    std::fs::create_dir(e.join("dir")).unwrap();
    std::fs::write(e.join("dir/kept"), "precious").unwrap();
    std::fs::write(e.join("file"), "precious").unwrap();
    let ns = own_ns();
    let to_dir = copy(r, pid, &who, &ns);
    let to_file = r.join(format!("craft-mutants-{pid}-{who}-{ns}-1"));
    symlink(e.join("dir"), &to_dir).unwrap();
    symlink(e.join("file"), &to_file).unwrap();
    sweep(r);
    assert!(
        std::fs::symlink_metadata(&to_dir).is_err(),
        "the link is removed"
    );
    assert!(
        std::fs::symlink_metadata(&to_file).is_err(),
        "the link is removed"
    );
    assert_eq!(read(&e.join("dir/kept")).as_deref(), Some("precious"));
    assert_eq!(read(&e.join("file")).as_deref(), Some("precious"));
}

#[test]
fn a_copy_that_stays_is_named_with_who_removes_it() {
    let root = crate::gate::tests::private_tmp::tempdir().unwrap();
    let known = path(root.path());
    super::NO_IDENTITY.with(|n| n.set(true));
    let unknown = path(root.path());
    super::NO_IDENTITY.with(|n| n.set(false));
    assert!(super::unjudgeable(&unknown), "{}", unknown.display());
    let note = remains_note(&unknown, Some("Permission denied"));
    assert!(
        note.contains(&unknown.display().to_string())
            && note.contains("Permission denied")
            && note.contains("by hand"),
        "{note}"
    );
    let note = remains_note(&known, None);
    assert!(
        note.contains("a later worker") && !note.contains("could not be removed"),
        "{note}"
    );
}

#[test]
fn the_copies_left_are_named_five_at_most() {
    let root = Path::new("/r");
    let left: Vec<PathBuf> = (0..7).map(|i| root.join(format!("c{i}"))).collect();
    let note = others_note(root, &left);
    assert!(
        note.starts_with("7 copies") && note.contains("/r/c4") && !note.contains("/r/c5"),
        "{note}"
    );
    assert!(note.ends_with(" and 2 more"), "{note}");
    let note = others_note(root, &left[..5]);
    assert!(
        note.ends_with("/r/c4"),
        "five are all named, none more: {note}"
    );
}

#[test]
fn a_copy_whose_maker_cannot_be_looked_up_is_left_as_it_stands() {
    let root = crate::gate::tests::private_tmp::tempdir().unwrap();
    let r = root.path();
    let who = craft_store::process_identity::query(std::process::id())
        .unwrap()
        .unwrap();
    // Process id 0 is one the store refuses to look up.
    let unlooked = copy(r, 0, &who, &own_ns());
    std::fs::create_dir_all(&unlooked).unwrap();
    let swept = sweep(r);
    assert!(unlooked.exists());
    assert!(
        swept.unjudged.is_empty() && swept.failed.is_empty(),
        "{swept:?}"
    );
}

#[test]
fn a_directory_its_group_may_write_passes_only_when_the_host_says_the_group_is_the_user_s_alone() {
    use std::os::unix::fs::MetadataExt;
    let home = private_dir();
    let root = home_root(home.path());
    ready(&root).unwrap();
    let craft = home.path().join(".craft");
    std::fs::set_permissions(&craft, std::fs::Permissions::from_mode(0o775)).unwrap();
    let gid = std::fs::metadata(&craft).unwrap().gid();
    let Some(private) = private_by_getent(gid) else {
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: this host's account sources cannot say whole who holds the group\n",
        ));
        return;
    };
    let judged = ready(&root);
    assert_eq!(judged.is_ok(), private, "{judged:?}");
    if !private {
        assert!(judged.unwrap_err().contains("chmod g-w"));
    }
}

/// Whether group `gid` is the user's alone, told apart from the code's own lookup: the account
/// sources `nsswitch.conf` names each list every account, `getent group` lists no member but the
/// user, and `getent passwd` names the user alone of the accounts whose primary group it is. None
/// where this host cannot say so whole.
fn private_by_getent(gid: u32) -> Option<bool> {
    if !cfg!(target_os = "linux") {
        return Some(false);
    }
    let nss = std::fs::read_to_string("/etc/nsswitch.conf").unwrap_or_default();
    let whole = nss.lines().all(|l| {
        let l = l.split('#').next().unwrap_or("");
        match l.split_once(':') {
            Some((db, src)) if ["passwd", "group", "initgroups"].contains(&db.trim()) => src
                .split_whitespace()
                .filter(|s| !s.starts_with('['))
                .all(|s| s == "files" || s == "systemd"),
            _ => true,
        }
    });
    if !whole {
        return None;
    }
    let getent = |args: &[&str]| {
        let out = std::process::Command::new("getent")
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8(out.stdout).ok())?
    };
    let me = nix::unistd::User::from_uid(nix::unistd::geteuid()).ok()??;
    if me.gid.as_raw() != gid {
        return Some(false);
    }
    let group = getent(&["group", &gid.to_string()])?;
    let members = group.trim_end().rsplit(':').next()?;
    let alone = members
        .split(',')
        .filter(|m| !m.is_empty())
        .all(|m| m == me.name);
    let passwd = getent(&["passwd"])?;
    let primaries: Vec<&str> = passwd
        .lines()
        .filter(|l| l.split(':').nth(3) == Some(&gid.to_string()))
        .filter_map(|l| l.split(':').next())
        .collect();
    Some(alone && primaries == [me.name.as_str()])
}
