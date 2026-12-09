//! Real directories' extended ACLs on macOS, set with `chmod +a`, read and judged on the way to
//! the copies (realm @nick/craft, node #920).

use super::super::super::{Me, ready, unsafe_dir};
use super::super::{ALLOW, DENY, Entry, FLAGS, RIGHTS, Read, Who};
use super::read;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

fn chmod(args: &[&str], at: &Path) {
    let ran = Command::new("chmod").args(args).arg(at).status().unwrap();
    assert!(ran.success(), "chmod {args:?} {}", at.display());
}

/// A root made ready under a private temp directory, and the directory above it, mode 0755.
fn way() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let home = crate::gate::tests::private_tmp::tempdir().unwrap();
    let way = home.path().join("way");
    let root = way.join("root");
    ready(&root).unwrap();
    std::fs::set_permissions(&way, std::fs::Permissions::from_mode(0o755)).unwrap();
    (home, way, root)
}

fn entries(at: &Path) -> Vec<Entry> {
    match read(at) {
        Read::Entries(entries) => entries,
        other @ (Read::None | Read::Failed(_)) => panic!("{}: {other:?}", at.display()),
    }
}

#[test]
fn a_plain_0755_directory_carries_no_acl_and_passes() {
    let (_home, way, root) = way();
    assert_eq!(read(&way), Read::None);
    ready(&root).unwrap();
}

#[test]
fn an_allow_letting_another_account_add_files_is_refused_with_a_fix_that_works() {
    let (_home, way, root) = way();
    chmod(&["+a", "user:daemon allow add_file"], &way);
    let read = entries(&way);
    assert!(
        matches!(read.as_slice(), [Entry { tag: ALLOW, who: Who::User(1, Some(name)), perms: 4, .. }] if name == "daemon"),
        "{read:?}"
    );
    let err = ready(&root).unwrap_err();
    let at = way.display().to_string();
    assert!(
        err.starts_with(&at) && err.contains("user daemon (1) write it (add_file)"),
        "{err}"
    );
    let fix = err
        .split("run `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap();
    assert_eq!(fix, format!("chmod -a \"user:daemon allow add_file\" {at}"));
    let ran = Command::new("sh").arg("-c").arg(fix).status().unwrap();
    assert!(ran.success(), "{fix}");
    assert_eq!(
        read_after(&way),
        Read::Entries(vec![]),
        "the fix drops the entry"
    );
    ready(&root).unwrap();
}

/// What the directory's ACL reads as once an entry is gone: none, or one with no entry left.
fn read_after(at: &Path) -> Read {
    match read(at) {
        Read::None => Read::Entries(vec![]),
        other @ (Read::Entries(_) | Read::Failed(_)) => other,
    }
}

#[test]
fn an_allow_letting_a_shared_group_add_subdirectories_is_refused() {
    let (_home, way, root) = way();
    chmod(&["+a", "group:staff allow add_subdirectory"], &way);
    let err = ready(&root).unwrap_err();
    assert!(
        err.contains("group staff (20)")
            && err.contains("chmod -a \"group:staff allow add_subdirectory\""),
        "{err}"
    );
}

/// Each right `chmod +a` sets, on a real directory: those that let another change what it holds or
/// who may refuse it, named in the fix; those that only read pass, each read back under its own
/// name. `synchronize`, which `chmod` does not spell, is left out.
#[test]
fn each_right_the_system_sets_is_judged_by_what_it_lets_another_do() {
    let (_home, way, root) = way();
    for right in [
        "add_file",
        "add_subdirectory",
        "delete_child",
        "writeattr",
        "writeextattr",
        "writesecurity",
        "chown",
    ] {
        chmod(&["+a", &format!("user:daemon allow {right}")], &way);
        let err = ready(&root).unwrap_err();
        assert!(
            err.contains(&format!("chmod -a \"user:daemon allow {right}\"")),
            "{right}: {err}"
        );
        chmod(&["-N"], &way);
    }
    for right in [
        "list",
        "search",
        "delete",
        "readattr",
        "readextattr",
        "readsecurity",
    ] {
        chmod(&["+a", &format!("user:daemon allow {right}")], &way);
        let read = entries(&way);
        let spelled: Vec<&str> = RIGHTS
            .iter()
            .filter(|r| read.iter().any(|e| e.perms & r.0 != 0))
            .map(|r| r.1)
            .collect();
        assert_eq!(spelled, [right], "{read:?}");
        ready(&root).unwrap_or_else(|e| panic!("{right}: {e}"));
        chmod(&["-N"], &way);
    }
}

#[test]
fn deny_entries_and_the_home_s_everyone_deny_delete_pass() {
    let (_home, way, root) = way();
    chmod(&["+a", "group:everyone deny delete"], &way);
    chmod(&["+a", "user:daemon deny add_file,delete_child"], &way);
    let read = entries(&way);
    assert!(
        read.len() == 2
            && read.iter().all(|e| e.tag == DENY)
            && read
                .iter()
                .any(|e| e.who == Who::Group(12, Some("everyone".into())) && e.perms == 1 << 4),
        "{read:?}"
    );
    ready(&root).unwrap();
}

/// The way through this user's home, as the copies' is under `~/.craft`, passes; what its ACL
/// holds is written out, so the run shows what macOS put there.
#[test]
fn the_way_through_the_home_passes() {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    drop(std::io::Write::write_all(
        &mut std::io::stderr(),
        format!("{}: {:?}\n", home.display(), read(&home)).as_bytes(),
    ));
    let meta = std::fs::symlink_metadata(&home).unwrap();
    assert_eq!(unsafe_dir(&home, &meta, &Me::now()), None);
    let dir = tempfile::Builder::new()
        .prefix(".craft-acl-")
        .tempdir_in(&home)
        .unwrap();
    ready(&dir.path().join("root")).unwrap();
}

/// An inheriting allow entry, as a real directory carries it: its flags read back as the system set
/// them, and the fix the refusal names, run, drops that entry.
#[test]
fn an_inheriting_allow_is_refused_with_a_fix_that_drops_it() {
    let (_home, way, root) = way();
    chmod(
        &[
            "+a",
            "user:daemon allow add_file,file_inherit,directory_inherit",
        ],
        &way,
    );
    let read = entries(&way);
    let flags: Vec<&str> = FLAGS
        .iter()
        .filter(|f| read.iter().any(|e| e.flags & f.0 != 0))
        .map(|f| f.1)
        .collect();
    assert_eq!(flags, ["file_inherit", "directory_inherit"], "{read:?}");
    let err = ready(&root).unwrap_err();
    let at = way.display().to_string();
    let fix = err
        .split("run `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap();
    assert_eq!(
        fix,
        format!("chmod -a \"user:daemon allow add_file,file_inherit,directory_inherit\" {at}")
    );
    let ran = Command::new("sh").arg("-c").arg(fix).status().unwrap();
    assert!(ran.success(), "{fix}");
    assert_eq!(read_after(&way), Read::Entries(vec![]), "the fix drops it");
    ready(&root).unwrap();
}

/// The fixes that name no holder, run on a real directory: `chmod -a# N` drops the entry the
/// refusal counted as the `N`th, not its neighbour, and `chmod -N` drops the whole ACL.
#[test]
fn the_fixes_by_place_and_of_the_whole_acl_drop_what_they_name() {
    let (_home, way, _root) = way();
    chmod(&["+a", "user:daemon deny delete"], &way);
    chmod(&["+a#", "1", "user:daemon allow add_file"], &way);
    let mut read = entries(&way);
    assert!(
        matches!(
            read.as_slice(),
            [Entry { tag: DENY, .. }, Entry { tag: ALLOW, .. }]
        ),
        "{read:?}"
    );
    // The refusal of an allow whose holder has no name names it by its place.
    read.last_mut().unwrap().who = Who::User(1, None);
    let why = super::super::other_writer(&read, u32::MAX - 1).unwrap();
    let at = way.display().to_string();
    let fix = why
        .split("run `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap()
        .replace("{dir}", &at);
    assert_eq!(fix, format!("chmod -a# 1 {at}"));
    let ran = Command::new("sh").arg("-c").arg(&fix).status().unwrap();
    assert!(ran.success(), "{fix}");
    let left = entries(&way);
    assert!(
        matches!(left.as_slice(), [Entry { tag: DENY, .. }]),
        "{left:?}"
    );
    chmod(&["+a", "user:daemon allow add_file"], &way);
    let whole = super::super::judge(Read::Failed("EIO".into()), u32::MAX - 1).unwrap();
    assert!(whole.contains("`chmod -N {dir}`"), "{whole}");
    chmod(&["-N"], &way);
    assert_eq!(read_after(&way), Read::Entries(vec![]));
}

/// A path that is gone reads as an ACL that could not be read, never as one with no ACL: the
/// system says ENOENT of both.
#[test]
fn a_path_that_is_gone_reads_as_failed_not_as_no_acl() {
    let (_home, way, _root) = way();
    let gone = way.join("gone");
    assert!(
        matches!(read(&gone), Read::Failed(ref why) if !why.is_empty()),
        "{:?}",
        read(&gone)
    );
}
