//! A directory on the copies' way judged by its owner, group and mode, the user's private group
//! read through an injected lookup (realm @nick/craft, node #653).
#![cfg(unix)]

use super::{GroupFacts, Me, judge_dir, lists_every_account, primaries_of};

const ME: u32 = 1000;

fn facts(members: &[&str], primaries: &[&str]) -> GroupFacts {
    GroupFacts {
        members: members.iter().map(|m| (*m).to_owned()).collect(),
        primaries: primaries.iter().map(|p| (*p).to_owned()).collect(),
    }
}

/// The user `me` of primary group 1000, the lookup answering `answer` for any group.
fn me(answer: Option<GroupFacts>) -> Me {
    Me::new(
        ME,
        Some(("me".into(), 1000)),
        Box::new(move |_| answer.clone()),
    )
}

#[test]
fn the_user_s_private_group_is_theirs_alone() {
    assert!(me(Some(facts(&[], &["me"]))).group_is_private(1000));
    assert!(
        me(Some(facts(&["me"], &["me"]))).group_is_private(1000),
        "listing the user alone"
    );
}

#[test]
fn a_group_shared_or_unknown_is_not_private() {
    assert!(
        !me(Some(facts(&["me", "them"], &["me"]))).group_is_private(1000),
        "another member"
    );
    assert!(
        !me(Some(facts(&[], &["me", "them"]))).group_is_private(1000),
        "another account's primary group"
    );
    assert!(
        !me(Some(facts(&[], &[]))).group_is_private(1000),
        "a lookup that does not find the user's own account says too little"
    );
    assert!(!me(None).group_is_private(1000), "a failed lookup");
    assert!(
        !me(Some(facts(&[], &["me"]))).group_is_private(1001),
        "not the user's primary group"
    );
    let unknown = Me::new(ME, None, Box::new(|_| Some(facts(&[], &["me"]))));
    assert!(
        !unknown.group_is_private(1000),
        "a user the system cannot tell"
    );
}

#[test]
fn a_private_group_is_looked_up_once() {
    let asked = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = asked.clone();
    let me = Me::new(
        ME,
        Some(("me".into(), 1000)),
        Box::new(move |_| {
            counted.set(counted.get() + 1);
            Some(facts(&[], &["me"]))
        }),
    );
    assert!(me.group_is_private(1000) && me.group_is_private(1000));
    assert_eq!(asked.get(), 1);
}

#[test]
fn a_directory_judged_by_its_owner_group_and_mode() {
    let none = |_: u32| false;
    let mine = |gid: u32| gid == 1000;
    let clean = || None;
    assert_eq!(
        judge_dir(true, (ME, 1000), 0o40700, ME, (&none, &clean, &clean)),
        None
    );
    assert_eq!(
        judge_dir(true, (0, 0), 0o40755, ME, (&none, &clean, &clean)),
        None,
        "root's own"
    );
    let shared = judge_dir(true, (0, 0), 0o41777, ME, (&none, &clean, &clean)).unwrap();
    assert!(
        shared.contains("lets every account create entries"),
        "{shared}"
    );
    let other = judge_dir(true, (1234, 1234), 0o40700, ME, (&none, &clean, &clean)).unwrap();
    assert!(other.contains("another user (uid 1234)"), "{other}");
    assert!(
        judge_dir(false, (ME, 1000), 0o100_600, ME, (&none, &clean, &clean))
            .unwrap()
            .contains("no directory")
    );
    let shared = judge_dir(true, (ME, 1000), 0o40775, ME, (&none, &clean, &clean)).unwrap();
    assert!(shared.contains("by its group ("), "{shared}");
    assert_eq!(
        judge_dir(true, (ME, 1000), 0o40775, ME, (&mine, &clean, &clean)),
        None,
        "the user's private group"
    );
    assert!(
        judge_dir(true, (ME, 1001), 0o40775, ME, (&mine, &clean, &clean))
            .unwrap()
            .contains("by its group ("),
        "a group not private"
    );
    assert!(
        judge_dir(true, (ME, 1000), 0o40777, ME, (&mine, &clean, &clean))
            .unwrap()
            .contains("by others ("),
        "a private group lets no one else write"
    );
    assert!(
        judge_dir(true, (ME, 1000), 0o40772, ME, (&none, &clean, &clean))
            .unwrap()
            .contains("by its group and others (")
    );
}

#[test]
fn the_accounts_of_a_primary_group_are_read_from_passwd() {
    let passwd = "root:x:0:0:root:/root:/bin/sh\nme:x:1000:1000::/home/me:/bin/sh\nthem:x:1001:1000::/home/them:/bin/sh\nother:x:1002:1002::/:/bin/sh\n";
    assert_eq!(
        primaries_of(passwd, 1000),
        Some(vec!["me".to_owned(), "them".to_owned()])
    );
    assert_eq!(primaries_of(passwd, 1003), Some(vec![]));
    assert_eq!(
        primaries_of("me:x:1000\n", 1000),
        None,
        "a line short of its group"
    );
    assert_eq!(
        primaries_of("me:x:1000:many:\n", 1000),
        None,
        "a group that is no number"
    );
}

/// What this host's own lookup says of the user's primary group: its holders where the host
/// answers — Linux, `getent passwd`, the group known, every account source listing whole — and
/// nothing, by the same reading, where it does not.
#[test]
fn this_host_says_who_holds_the_user_s_primary_group() {
    let uid = nix::unistd::geteuid();
    let me = nix::unistd::User::from_uid(uid).unwrap().unwrap();
    // A lookup that fails is one that says nothing, as the lookup under test takes it.
    let group = nix::unistd::Group::from_gid(me.gid).ok().flatten();
    let getent = std::process::Command::new("getent")
        .arg("passwd")
        .output()
        .is_ok_and(|o| o.status.success());
    let whole = super::nss_text(std::fs::read_to_string("/etc/nsswitch.conf"))
        .as_deref()
        .is_some_and(lists_every_account);
    let answers = cfg!(target_os = "linux") && getent && group.is_some() && whole;
    let facts = super::group_facts(me.gid.as_raw());
    let Some(group) = group.filter(|_| answers) else {
        // Written to the process's stderr, which a passing test's output keeps: why it says nothing.
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            format!(
                "this host's own lookup says nothing: linux {}, getent {getent}, every source whole {whole}\n",
                cfg!(target_os = "linux")
            )
            .as_bytes(),
        ));
        assert!(facts.is_none(), "{facts:?}");
        return;
    };
    let facts = facts.expect("the host answers its own lookup");
    assert!(facts.primaries.contains(&me.name), "{facts:?}");
    assert_eq!(facts.members, group.mem);
}

#[test]
fn only_sources_that_list_every_account_are_trusted_to_name_a_group_s_holders() {
    let ubuntu = "# comment\npasswd:         files systemd\ngroup:          files systemd\nhosts: files dns\n";
    assert!(lists_every_account(ubuntu));
    assert!(
        lists_every_account(""),
        "no file: every lookup reads the local files"
    );
    assert!(
        lists_every_account("passwd: files # sss once\n"),
        "a comment is no source"
    );
    assert!(
        lists_every_account("passwd: files [NOTFOUND=return] systemd\n"),
        "an action is no source"
    );
    for (says, text) in [
        ("sssd", "passwd: files sss\ngroup: files sss\n"),
        ("ldap groups", "passwd: files\ngroup: files ldap\n"),
        ("nis by compat", "passwd: compat\n"),
        ("winbind", "passwd: files winbind\n"),
        ("sssd memberships", "passwd: files\ninitgroups: files sss\n"),
    ] {
        assert!(!lists_every_account(text), "{says}");
    }
}

#[test]
fn a_lookup_under_a_source_that_does_not_list_every_account_says_nothing() {
    let gid = nix::unistd::getegid().as_raw();
    assert!(super::group_facts_under("passwd: files sss\n", gid).is_none());
    let getent = std::process::Command::new("getent")
        .arg("passwd")
        .output()
        .is_ok_and(|o| o.status.success());
    if getent {
        assert!(
            super::group_facts_under("passwd: files\n", gid).is_some(),
            "the same lookup under files alone answers"
        );
    }
}

#[test]
fn an_nsswitch_that_is_missing_reads_the_local_files_and_one_unreadable_says_nothing() {
    use std::io::{Error, ErrorKind};
    assert_eq!(
        super::nss_text(Ok("passwd: files\n".into())).as_deref(),
        Some("passwd: files\n")
    );
    assert_eq!(
        super::nss_text(Err(Error::from(ErrorKind::NotFound))).as_deref(),
        Some("")
    );
    assert_eq!(
        super::nss_text(Err(Error::from(ErrorKind::PermissionDenied))),
        None
    );
}

#[test]
fn a_private_group_s_pass_holds_only_when_its_acl_lets_no_one_else_write() {
    let mine = |gid: u32| gid == 1000;
    let none = |_: u32| false;
    let clean = || None;
    let written = || Some("has an ACL letting user 65534 write it".to_owned());
    let why = judge_dir(true, (ME, 1000), 0o40770, ME, (&mine, &written, &clean)).unwrap();
    assert!(why.contains("user 65534"), "{why}");
    let unread =
        || -> Option<String> { panic!("the ACL is read only for the private group's pass") };
    assert_eq!(
        judge_dir(true, (ME, 1000), 0o40750, ME, (&mine, &unread, &clean)),
        None
    );
    assert!(judge_dir(true, (ME, 1000), 0o40770, ME, (&none, &unread, &clean)).is_some());
    assert!(
        judge_dir(true, (0, 0), 0o41777, ME, (&mine, &unread, &clean)).is_some(),
        "sticky, open to all"
    );
}

/// Over a real ACL, where `setfacl` is on this host's PATH; elsewhere it says why it did not run.
#[test]
fn a_directory_a_real_acl_lets_another_account_write_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let setfacl = |args: &[&str]| std::process::Command::new("setfacl").args(args).status();
    if !setfacl(&["--version"]).is_ok_and(|s| s.success()) {
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: setfacl is not on this host's PATH, so no real ACL was set\n",
        ));
        return;
    }
    let home = crate::gate::tests::private_tmp::tempdir().unwrap();
    std::fs::set_permissions(home.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    let root = home.path().join("way/root");
    super::ready(&root).unwrap();
    let way = home.path().join("way");
    std::fs::set_permissions(&way, std::fs::Permissions::from_mode(0o770)).unwrap();
    let gid = std::os::unix::fs::MetadataExt::gid(&std::fs::metadata(&way).unwrap());
    let private = Me::now().group_is_private(gid);
    assert_eq!(super::ready(&root).is_ok(), private, "the mode alone");
    let at = way.display().to_string();
    assert!(setfacl(&["-m", "u:nobody:rwx", &at]).unwrap().success());
    let err = super::ready(&root).unwrap_err();
    assert!(err.contains(&at), "{err}");
    if private {
        assert!(err.contains("setfacl -x u:"), "{err}");
    }
    assert!(setfacl(&["-b", &at]).unwrap().success());
    std::fs::set_permissions(&way, std::fs::Permissions::from_mode(0o770)).unwrap();
    assert!(setfacl(&["-m", "g:nogroup:rwx", &at]).unwrap().success());
    let err = super::ready(&root).unwrap_err();
    if private {
        assert!(err.contains("setfacl -x g:"), "{err}");
    }
    assert!(setfacl(&["-b", &at]).unwrap().success());
    std::fs::set_permissions(&way, std::fs::Permissions::from_mode(0o770)).unwrap();
    assert!(setfacl(&["-m", "m::rwx", &at]).unwrap().success());
    assert_eq!(super::ready(&root).is_ok(), private, "a mask alone");
}

#[test]
fn a_directory_that_carries_an_nfs4_acl_is_refused_whatever_its_mode() {
    let mine = |gid: u32| gid == 1000;
    let clean = || None;
    let carried = || Some("carries an NFSv4 ACL, which craft does not read".to_owned());
    for mode in [0o40700, 0o40755, 0o41777] {
        let why = judge_dir(true, (ME, 1000), mode, ME, (&mine, &clean, &carried)).unwrap();
        assert!(why.contains("NFSv4"), "{mode:o}: {why}");
    }
    assert_eq!(
        judge_dir(true, (ME, 1000), 0o40700, ME, (&mine, &clean, &clean)),
        None
    );
}

/// Off macOS the ACL no mode bit bounds is an `NFSv4` one, asked of every directory: one whose
/// attribute cannot be asked for is not judged safe.
#[cfg(target_os = "linux")]
#[test]
fn off_macos_a_directory_whose_nfs4_acl_cannot_be_asked_for_is_refused() {
    let why = super::unbounded(std::path::Path::new("/nonexistent/craft-dir"), ME).unwrap();
    assert!(why.contains("NFSv4 ACL"), "{why}");
}

/// The sticky bit lets no directory pass: it stops no one making a new entry there, such as a
/// cargo config, so one open to all, as a shared temp directory is, is refused with that cause and
/// the way out, and one a group may write is judged by its group and ACL.
#[test]
fn a_sticky_directory_is_judged_as_any_other_and_one_open_to_all_is_refused_with_the_way_out() {
    let mine = |gid: u32| gid == 1000;
    let none = |_: u32| false;
    let clean = || None;
    let unread =
        || -> Option<String> { panic!("no ACL is read for a group that is not the user's") };
    for (owner, private) in [((0, 0), &none as &dyn Fn(u32) -> bool), ((ME, 1000), &mine)] {
        let why = judge_dir(true, owner, 0o41777, ME, (private, &unread, &clean)).unwrap();
        assert!(
            why.contains("lets every account create entries")
                && why.contains("`.cargo/config.toml` planted there would be read")
                && why.contains(
                    "keep HOME, `~/.craft` and the run directory off a shared temp directory"
                ),
            "{why}"
        );
    }
    for mode in [0o41770, 0o41775] {
        let why = judge_dir(true, (0, 4), mode, ME, (&none, &unread, &clean)).unwrap();
        assert!(why.contains("writable by its group"), "{mode:o}: {why}");
    }
    let written = || Some("has an ACL letting user 65534 write it".to_owned());
    let why = judge_dir(true, (ME, 1000), 0o41770, ME, (&mine, &written, &clean)).unwrap();
    assert!(why.contains("user 65534"), "{why}");
    assert_eq!(
        judge_dir(true, (ME, 1000), 0o41770, ME, (&mine, &clean, &clean)),
        None,
        "the user's private group, sticky"
    );
}

/// A way through this host's temp directory, where a sticky directory open to all stands on it, is
/// refused at that directory, named with why and the way out.
#[cfg(unix)]
#[test]
fn a_way_through_a_shared_temp_directory_is_refused_at_it() {
    use std::os::unix::fs::MetadataExt;
    let tmp = tempfile::tempdir().unwrap();
    let shared = tmp
        .path()
        .ancestors()
        .find(|a| std::fs::metadata(a).is_ok_and(|m| m.mode() & 0o1002 == 0o1002));
    let Some(shared) = shared else {
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: this host's temp directory has no sticky directory open to all above it\n",
        ));
        return;
    };
    let err = super::ready(&tmp.path().join("root")).unwrap_err();
    assert!(
        err.starts_with(&format!(
            "{} lets every account create entries",
            shared.display()
        )) && err.contains("off a shared temp directory"),
        "{err}"
    );
}

/// The POSIX access ACL of `dir` set to `entries`, each `(tag, perm, id)`, in the attribute's
/// binary form, with no `setfacl`; `false` where its file system keeps no POSIX ACL.
#[cfg(target_os = "linux")]
fn set_acl(dir: &std::path::Path, entries: &[(u16, u16, u32)]) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let mut value = 2_u32.to_le_bytes().to_vec();
    for (tag, perm, id) in entries {
        value.extend(tag.to_le_bytes());
        value.extend(perm.to_le_bytes());
        value.extend(id.to_le_bytes());
    }
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).unwrap();
    #[expect(
        unsafe_code,
        reason = "lsetxattr has no safe wrapper in the standard library or nix"
    )]
    // SAFETY: `path` and the name are NUL-terminated C strings that outlive the call, and `value`
    // is readable for the length the call is given.
    let n = unsafe {
        nix::libc::lsetxattr(
            path.as_ptr(),
            c"system.posix_acl_access".as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
        )
    };
    if n == 0 {
        return true;
    }
    let e = std::io::Error::last_os_error();
    assert_eq!(e.raw_os_error(), Some(nix::libc::EOPNOTSUPP), "{e}");
    false
}

/// Over a real POSIX ACL, written without `setfacl`, and the directory's group told the user's
/// private one whatever this host says: the private group's pass refuses an ACL that lets another
/// user or group write, and takes one whose mask lets no named entry in.
#[cfg(target_os = "linux")]
#[test]
fn a_real_acl_behind_the_private_groups_pass_is_read_and_judged() {
    use std::os::unix::fs::MetadataExt;
    const UNDEFINED: u32 = u32::MAX;
    let dir = crate::gate::tests::private_tmp::tempdir().unwrap();
    let meta = || std::fs::symlink_metadata(dir.path()).unwrap();
    let (uid, gid) = (meta().uid(), meta().gid());
    let me = Me::new(
        uid,
        Some(("me".into(), gid)),
        Box::new(|_| Some(facts(&[], &["me"]))),
    );
    // In the order the kernel takes them: by tag.
    let with = |named: (u16, u16, u32)| {
        let mut all = vec![
            (0x01, 7, UNDEFINED),
            named,
            (0x04, 7, UNDEFINED),
            (0x10, 7, UNDEFINED),
            (0x20, 0, UNDEFINED),
        ];
        all.sort_by_key(|e| e.0);
        all
    };
    if !set_acl(dir.path(), &with((0x02, 7, 65534))) {
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: this file system keeps no POSIX ACL\n",
        ));
        return;
    }
    assert_eq!(meta().mode() & 0o070, 0o070, "the mask is the group bits");
    let why = super::unsafe_dir(dir.path(), &meta(), &me).unwrap();
    assert!(why.contains("setfacl -x u:65534"), "{why}");
    assert!(set_acl(dir.path(), &with((0x08, 6, 65534))));
    let why = super::unsafe_dir(dir.path(), &meta(), &me).unwrap();
    assert!(why.contains("setfacl -x g:65534"), "{why}");
    assert!(set_acl(dir.path(), &with((0x02, 5, 65534))));
    assert_eq!(
        super::unsafe_dir(dir.path(), &meta(), &me),
        None,
        "a named user who may only read"
    );
    // A named user and group who may write, behind a mask that takes the write away.
    let masked = |mask: u16| {
        let mut all = with((0x02, 7, 65534));
        all.push((0x08, 7, 65533));
        for e in &mut all {
            if e.0 == 0x10 {
                e.1 = mask;
            }
        }
        all.sort_by_key(|e| e.0);
        all
    };
    assert!(set_acl(dir.path(), &masked(5)));
    assert_eq!(meta().mode() & 0o070, 0o050, "the mask is the group bits");
    assert_eq!(
        super::unsafe_dir(dir.path(), &meta(), &me),
        None,
        "a mask that lets no named entry write"
    );
    assert!(set_acl(dir.path(), &masked(6)));
    let why = super::unsafe_dir(dir.path(), &meta(), &me).unwrap();
    assert!(why.contains("setfacl -x u:65534"), "{why}");
}

/// The ACL no mode bit bounds is asked of every directory on the way, through the same judgement
/// as its mode: a directory whose `NFSv4` ACL cannot be asked for is refused, though its mode is
/// the user's alone.
#[cfg(target_os = "linux")]
#[test]
fn the_way_asks_each_directory_for_its_nfs4_acl() {
    let mine = crate::gate::tests::private_tmp::tempdir().unwrap();
    let meta = std::fs::symlink_metadata(mine.path()).unwrap();
    let me = Me::now();
    assert_eq!(super::unsafe_dir(mine.path(), &meta, &me), None);
    let gone = mine.path().join("gone");
    let why = super::unsafe_dir(&gone, &meta, &me).unwrap();
    assert!(
        why.starts_with(&gone.display().to_string()) && why.contains("NFSv4 ACL"),
        "{why}"
    );
}

/// The user's own lookup is the host's: on Linux, where the account sources can say it whole, it
/// answers as the databases do; elsewhere it says nothing.
#[cfg(unix)]
#[test]
fn this_users_lookup_reads_the_databases_on_linux_alone() {
    let gid = nix::unistd::getegid().as_raw();
    let now = (Me::now().lookup)(gid);
    if !cfg!(target_os = "linux") {
        assert!(now.is_none(), "{now:?}");
        return;
    }
    let Some(host) = super::group_facts_on(true, gid) else {
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: this host's account sources cannot name a group's holders whole\n",
        ));
        return;
    };
    let Some(facts) = now else {
        panic!("this host answers ({host:?}), and the user's own lookup said nothing");
    };
    assert_eq!(format!("{facts:?}"), format!("{host:?}"));
}

/// Only Linux's lookup is read: on macOS, where Directory Services names a group's members and
/// users share `staff`, no group is told the user's own, whatever the local files say.
#[test]
fn the_private_groups_pass_is_linux_only() {
    let gid = nix::unistd::getegid().as_raw();
    assert!(super::group_facts_on(false, gid).is_none());
    let answers = std::process::Command::new("getent")
        .arg("passwd")
        .output()
        .is_ok_and(|o| o.status.success());
    let nss = std::fs::read_to_string("/etc/nsswitch.conf").unwrap_or_default();
    if cfg!(target_os = "linux") && answers && lists_every_account(&nss) {
        assert!(super::group_facts_on(true, gid).is_some());
    }
}
