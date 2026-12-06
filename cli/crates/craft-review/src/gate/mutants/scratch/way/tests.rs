//! A directory on the copies' way judged by its owner, group and mode, the user's private group
//! read through an injected lookup (realm @nick/craft, node #653).

use super::{GroupFacts, Me, judge_dir};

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
