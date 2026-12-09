//! A directory's extended ACL on macOS (realm @nick/craft, node #920): entries of allow and deny
//! that no mode bit bounds, read through the system's own ACL calls ([`macos`]) entry by entry —
//! not through `acl_to_text`, which leaves out an entry it cannot read whole. A deny entry takes
//! rights away, so it passes, the `everyone deny delete` macOS puts on a home among them; an allow
//! entry that lets anyone but the user (or root, who may write anything) write the directory
//! refuses it, named with its fix. An ACL that cannot be read, or an entry that cannot be told —
//! a kind that is neither allow nor deny, a right craft does not know, a holder no account names
//! — says the directory is not known safe (#910).

#[cfg(target_os = "macos")]
mod macos;

#[cfg(target_os = "macos")]
pub(super) use macos::read;

/// `ACL_EXTENDED_ALLOW` and `ACL_EXTENDED_DENY`, macOS's two kinds of entry.
pub(super) const ALLOW: i32 = 1;
pub(super) const DENY: i32 = 2;

/// Whom an entry speaks for, as its holder's UUID resolves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Who {
    /// An account, by uid, and its name where the system knows it.
    User(u32, Option<String>),
    /// A group, by gid, and its name where the system knows it.
    Group(u32, Option<String>),
    /// A holder that resolves to no account or group.
    Unknown,
}

/// One entry of an extended ACL, in the ACL's order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Entry {
    /// Its kind: [`ALLOW`], [`DENY`], or another the caller cannot tell.
    pub tag: i32,
    pub who: Who,
    /// Its rights, `acl_perm_t` bits.
    pub perms: u64,
    /// Its inheritance flags, `acl_flag_t` bits.
    pub flags: u32,
}

/// What reading a directory's extended ACL came to.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Read {
    /// It has none.
    None,
    Entries(Vec<Entry>),
    /// It could not be read: why.
    Failed(String),
}

/// The rights of a directory's entry by `acl_perm_t` bit, as `chmod -a` spells them, and whether
/// each lets its holder change what the directory holds or who may.
const RIGHTS: [(u64, &str, bool); 14] = [
    (1 << 1, "list", false),
    (1 << 2, "add_file", true),
    (1 << 3, "search", false),
    (1 << 4, "delete", false),
    (1 << 5, "add_subdirectory", true),
    (1 << 6, "delete_child", true),
    (1 << 7, "readattr", false),
    (1 << 8, "writeattr", true),
    (1 << 9, "readextattr", false),
    (1 << 10, "writeextattr", true),
    (1 << 11, "readsecurity", false),
    (1 << 12, "writesecurity", true),
    (1 << 13, "chown", true),
    (1 << 20, "synchronize", false),
];

/// The inheritance flags `chmod -a` spells beside the rights.
const FLAGS: [(u32, &str); 4] = [
    (1 << 5, "file_inherit"),
    (1 << 6, "directory_inherit"),
    (1 << 7, "limit_inherit"),
    (1 << 8, "only_inherit"),
];

/// What `read` says against a directory for the user `me`, over `{dir}`; none when nothing.
pub(super) fn judge(read: Read, me: u32) -> Option<String> {
    match read {
        Read::None => None,
        Read::Failed(why) => Some(format!(
            "may carry an ACL letting others write it, and it could not be read ({why}) (run `chmod -N {{dir}}` to drop it)"
        )),
        Read::Entries(entries) => other_writer(&entries, me),
    }
}

/// What in `entries` lets another than `me` or root write the directory, with the fix spelled
/// over `{dir}`; none when nothing does.
pub(super) fn other_writer(entries: &[Entry], me: u32) -> Option<String> {
    let known = RIGHTS.iter().fold(0, |all, r| all | r.0);
    let writes = RIGHTS.iter().filter(|r| r.2).fold(0, |all, r| all | r.0);
    entries.iter().enumerate().find_map(|(at, e)| {
        let unknown = || {
            format!(
                "has an ACL entry craft cannot tell (kind {}, rights {:#x}) (run `chmod -a# {at} {{dir}}` to drop it, or `chmod -N {{dir}}` to drop the ACL)",
                e.tag, e.perms
            )
        };
        match e.tag {
            DENY => None,
            ALLOW if e.perms & !known != 0 => Some(unknown()),
            ALLOW if e.perms & writes == 0 => None,
            ALLOW => match &e.who {
                Who::User(id, _) if *id == me || *id == 0 => None,
                Who::User(id, name) => Some(named(at, ("user", *id, name.as_deref()), e)),
                Who::Group(id, name) => Some(named(at, ("group", *id, name.as_deref()), e)),
                Who::Unknown => Some(unknown()),
            },
            _ => Some(unknown()),
        }
    })
}

/// The refusal of allow entry `e`, the `at`th, held by the `(kind, id, name)` it names: whom it
/// lets write, and its fix.
fn named(at: usize, (kind, id, name): (&str, u32, Option<&str>), e: &Entry) -> String {
    let mut spelled: Vec<&str> = RIGHTS
        .iter()
        .filter(|r| e.perms & r.0 != 0)
        .map(|r| r.1)
        .collect();
    spelled.extend(FLAGS.iter().filter(|f| e.flags & f.0 != 0).map(|f| f.1));
    let rights = spelled.join(",");
    let (holder, drop) = match name {
        Some(name) => (
            format!("{kind} {name} ({id})"),
            format!("chmod -a \"{kind}:{name} allow {rights}\" {{dir}}"),
        ),
        None => (format!("{kind} {id}"), format!("chmod -a# {at} {{dir}}")),
    };
    format!(
        "has an ACL letting {holder} write it ({rights}) (run `{drop}` to drop the entry, or `chmod -N {{dir}}` to drop the ACL)"
    )
}

#[cfg(test)]
mod tests;
