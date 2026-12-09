//! Extended ACL entries judged as macOS hands them over, on fixture entries (realm @nick/craft,
//! node #920).

use super::{ALLOW, DENY, Entry, Read, Who, judge, other_writer};

const ME: u32 = 501;
const ADD_FILE: u64 = 1 << 2;
const DELETE: u64 = 1 << 4;
const READS: u64 = (1 << 1) | (1 << 3) | (1 << 7) | (1 << 9) | (1 << 11) | (1 << 20);

fn entry(tag: i32, who: Who, perms: u64) -> Entry {
    Entry {
        tag,
        who,
        perms,
        flags: 0,
    }
}

fn daemon() -> Who {
    Who::User(1, Some("daemon".into()))
}

fn everyone() -> Who {
    Who::Group(12, Some("everyone".into()))
}

#[test]
fn the_home_s_everyone_deny_delete_and_any_deny_pass() {
    assert_eq!(
        other_writer(&[entry(DENY, everyone(), DELETE)], ME),
        None,
        "everyone deny delete"
    );
    assert_eq!(
        other_writer(&[entry(DENY, daemon(), u64::MAX)], ME),
        None,
        "a deny takes rights away, whatever they are"
    );
    assert_eq!(
        other_writer(&[entry(DENY, Who::Unknown, ADD_FILE)], ME),
        None,
        "whoever it holds"
    );
}

#[test]
fn an_allow_that_lets_another_only_read_passes() {
    for who in [daemon(), everyone(), Who::Unknown] {
        assert_eq!(
            other_writer(&[entry(ALLOW, who.clone(), READS | DELETE)], ME),
            None,
            "{who:?}"
        );
    }
}

#[test]
fn each_right_that_writes_refuses_an_allow_to_another() {
    let rights = [
        (1 << 2, "add_file"),
        (1 << 5, "add_subdirectory"),
        (1 << 6, "delete_child"),
        (1 << 8, "writeattr"),
        (1 << 10, "writeextattr"),
        (1 << 12, "writesecurity"),
        (1 << 13, "chown"),
    ];
    for (bit, name) in rights {
        let why = other_writer(&[entry(ALLOW, daemon(), bit)], ME).unwrap();
        assert!(
            why.contains(&format!("chmod -a \"user:daemon allow {name}\" {{dir}}")),
            "{name}: {why}"
        );
    }
}

#[test]
fn an_allow_to_another_is_named_with_its_fix() {
    let why = other_writer(
        &[
            entry(DENY, everyone(), DELETE),
            entry(ALLOW, daemon(), ADD_FILE | (1 << 1)),
        ],
        ME,
    )
    .unwrap();
    assert_eq!(
        why,
        "has an ACL letting user daemon (1) write it (list,add_file) (run `chmod -a \"user:daemon allow list,add_file\" {dir}` to drop the entry, or `chmod -N {dir}` to drop the ACL)"
    );
    let group = other_writer(
        &[entry(ALLOW, Who::Group(20, Some("staff".into())), ADD_FILE)],
        ME,
    )
    .unwrap();
    assert!(
        group.contains("group staff (20)")
            && group.contains("chmod -a \"group:staff allow add_file\" {dir}"),
        "{group}"
    );
}

#[test]
fn an_entry_whose_holder_has_no_name_is_dropped_by_its_place() {
    let why = other_writer(
        &[
            entry(DENY, everyone(), DELETE),
            entry(ALLOW, Who::User(4242, None), ADD_FILE),
        ],
        ME,
    )
    .unwrap();
    assert!(
        why.contains("user 4242 write it") && why.contains("chmod -a# 1 {dir}"),
        "{why}"
    );
}

#[test]
fn inheritance_flags_are_spelled_in_the_fix() {
    let mut e = entry(ALLOW, daemon(), ADD_FILE);
    e.flags = (1 << 4) | (1 << 5) | (1 << 6) | (1 << 7) | (1 << 8);
    let why = other_writer(&[e], ME).unwrap();
    assert!(
        why.contains(
            "allow add_file,file_inherit,directory_inherit,limit_inherit,only_inherit\" {dir}"
        ),
        "{why}"
    );
}

#[test]
fn the_user_and_root_may_write() {
    for id in [ME, 0] {
        assert_eq!(
            other_writer(&[entry(ALLOW, Who::User(id, None), 0x10_3ffe)], ME),
            None,
            "{id}"
        );
    }
}

#[test]
fn an_entry_craft_cannot_tell_refuses() {
    for (says, e) in [
        ("a kind neither allow nor deny", entry(0, daemon(), 0)),
        (
            "a right craft does not know",
            entry(ALLOW, Who::User(ME, None), 1 << 23),
        ),
        (
            "a holder no account names",
            entry(ALLOW, Who::Unknown, ADD_FILE),
        ),
    ] {
        let why = other_writer(&[entry(DENY, everyone(), DELETE), e], ME).unwrap();
        assert!(
            why.contains("craft cannot tell")
                && why.contains("chmod -a# 1 {dir}")
                && why.contains("chmod -N {dir}"),
            "{says}: {why}"
        );
    }
}

#[test]
fn an_acl_that_cannot_be_read_refuses_and_none_passes() {
    assert_eq!(judge(Read::None, ME), None);
    assert_eq!(judge(Read::Entries(vec![]), ME), None);
    let why = judge(Read::Failed("EIO".into()), ME).unwrap();
    assert!(
        why.contains("could not be read (EIO)") && why.contains("chmod -N {dir}"),
        "{why}"
    );
    assert!(judge(Read::Entries(vec![entry(ALLOW, daemon(), ADD_FILE)]), ME).is_some());
}
