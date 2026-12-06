//! A directory on the copies' way judged by its owner, group and mode, the user's private group
//! read through an injected lookup (realm @nick/craft, node #653).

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
    assert_eq!(judge_dir(true, (ME, 1000), 0o40700, ME, &none), None);
    assert_eq!(
        judge_dir(true, (0, 0), 0o40755, ME, &none),
        None,
        "root's own"
    );
    assert_eq!(
        judge_dir(true, (0, 0), 0o41777, ME, &none),
        None,
        "sticky, open to all"
    );
    let other = judge_dir(true, (1234, 1234), 0o40700, ME, &none).unwrap();
    assert!(other.contains("another user (uid 1234)"), "{other}");
    assert!(
        judge_dir(false, (ME, 1000), 0o100_600, ME, &none)
            .unwrap()
            .contains("no directory")
    );
    let shared = judge_dir(true, (ME, 1000), 0o40775, ME, &none).unwrap();
    assert!(shared.contains("by its group ("), "{shared}");
    assert_eq!(
        judge_dir(true, (ME, 1000), 0o40775, ME, &mine),
        None,
        "the user's private group"
    );
    assert!(
        judge_dir(true, (ME, 1001), 0o40775, ME, &mine)
            .unwrap()
            .contains("by its group ("),
        "a group not private"
    );
    assert!(
        judge_dir(true, (ME, 1000), 0o40777, ME, &mine)
            .unwrap()
            .contains("by others ("),
        "a private group lets no one else write"
    );
    assert!(
        judge_dir(true, (ME, 1000), 0o40772, ME, &none)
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

#[test]
fn this_host_says_who_holds_the_user_s_primary_group() {
    let uid = nix::unistd::geteuid();
    let me = nix::unistd::User::from_uid(uid).unwrap().unwrap();
    let getent = std::process::Command::new("getent")
        .arg("passwd")
        .output()
        .is_ok_and(|o| o.status.success());
    if !getent {
        // Written to the process's stderr, which a passing test's output keeps: why it says nothing.
        drop(std::io::Write::write_all(
            &mut std::io::stderr(),
            b"skipped: `getent passwd` does not answer on this host\n",
        ));
        return;
    }
    let facts = super::group_facts(me.gid.as_raw()).expect("the host answers its own lookup");
    assert!(facts.primaries.contains(&me.name), "{facts:?}");
    let group = nix::unistd::Group::from_gid(me.gid).unwrap().unwrap();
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
