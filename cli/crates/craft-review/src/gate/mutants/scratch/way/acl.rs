//! A directory's POSIX access ACL (realm @nick/craft, node #653), read where its mode cannot say
//! who may write it: with an extended ACL the mode's group bits are the ACL's mask, so a named user
//! or group the ACL lets write hides behind a group the mode shows as the user's own. Read from the
//! `system.posix_acl_access` extended attribute in its documented binary form (Linux's
//! `acl_xattr.h`: a little-endian version 2, then 8-byte entries of tag, permissions and id), with
//! `lgetxattr` through `nix`'s `libc` — no `getfacl`, which many hosts lack — and read fail-safe:
//! an attribute that cannot be read, or is not in that form, or a file system that keeps no
//! POSIX ACL and so may keep another kind, says the directory is not known safe.

use std::path::Path;

/// What a directory's access ACL is.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Acl {
    /// It has none beyond its mode.
    None,
    /// Its entries, in the attribute's order.
    Entries(Vec<Entry>),
    /// It could not be read, or not understood: why.
    Unknown(String),
}

/// One entry of an ACL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Entry {
    pub tag: u16,
    pub perm: u16,
    pub id: u32,
}

const VERSION: u32 = 2;
const USER: u16 = 0x02;
const GROUP: u16 = 0x08;
const MASK: u16 = 0x10;
const WRITE: u16 = 0x02;

/// The ACL in `bytes`, as the attribute holds it.
pub(super) fn parse(bytes: &[u8]) -> Acl {
    let Some((head, rest)) = bytes.split_first_chunk::<4>() else {
        return Acl::Unknown("its ACL is shorter than its header".into());
    };
    let version = u32::from_le_bytes(*head);
    if version != VERSION {
        return Acl::Unknown(format!("its ACL is of version {version}, not {VERSION}"));
    }
    let (entries, left) = rest.as_chunks::<8>();
    if !left.is_empty() {
        return Acl::Unknown("its ACL ends inside an entry".into());
    }
    Acl::Entries(
        entries
            .iter()
            .map(|&[t0, t1, p0, p1, i0, i1, i2, i3]| Entry {
                tag: u16::from_le_bytes([t0, t1]),
                perm: u16::from_le_bytes([p0, p1]),
                id: u32::from_le_bytes([i0, i1, i2, i3]),
            })
            .collect(),
    )
}

/// What in `acl` lets another than the user `me` write the directory, its owning group aside —
/// the caller judged that group the user's own —, with the fix spelled over `{dir}`; none when
/// nothing does.
pub(super) fn other_writer(acl: &Acl, me: u32) -> Option<String> {
    let entries = match acl {
        Acl::None => return None,
        Acl::Unknown(why) => {
            return Some(format!(
                "may carry an ACL letting others write it, and {why} (run `setfacl -b {{dir}}` to drop any, or `chmod g-w {{dir}}`)"
            ));
        }
        Acl::Entries(entries) => entries,
    };
    // No mask: no named entry, and the group entry is the mode's.
    let mask = entries
        .iter()
        .find(|e| e.tag == MASK)
        .map_or(u16::MAX, |e| e.perm);
    entries
        .iter()
        .filter(|e| e.perm & mask & WRITE != 0)
        .find_map(|e| match e.tag {
            USER if e.id != me => Some(format!(
                "has an ACL letting user {} write it (run `setfacl -x u:{} {{dir}}`, or `setfacl -b {{dir}}` to drop the ACL)",
                e.id, e.id
            )),
            GROUP => Some(format!(
                "has an ACL letting group {} write it (run `setfacl -x g:{} {{dir}}`, or `setfacl -b {{dir}}` to drop the ACL)",
                e.id, e.id
            )),
            // The owning group's own entry is the caller's to judge; the others let no one else in.
            _ => None,
        })
}

/// The access ACL of `dir`, not following a link.
#[cfg(target_os = "linux")]
pub(super) fn read(dir: &Path) -> Acl {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return Acl::Unknown("its path holds a NUL byte".into());
    };
    let mut buf = vec![0_u8; 4096];
    #[expect(
        unsafe_code,
        reason = "lgetxattr has no safe wrapper in the standard library or nix"
    )]
    // SAFETY: `path` and the name are NUL-terminated C strings that outlive the call, and `buf`
    // is writable for `buf.len()` bytes, the size the call is given.
    let n = unsafe {
        nix::libc::lgetxattr(
            path.as_ptr(),
            c"system.posix_acl_access".as_ptr(),
            buf.as_mut_ptr().cast(),
            buf.len(),
        )
    };
    let Ok(n) = usize::try_from(n) else {
        return refused(&std::io::Error::last_os_error());
    };
    buf.truncate(n);
    parse(&buf)
}

/// What a failed read of the attribute says: only its absence (`ENODATA`) proves no ACL. A file
/// system that keeps no POSIX ACL (`ENOTSUP`: NFS among them) may keep another kind, `NFSv4`'s,
/// which this does not read; any other failure is a read that did not happen.
#[cfg(target_os = "linux")]
fn refused(e: &std::io::Error) -> Acl {
    match e.raw_os_error() {
        Some(nix::libc::ENODATA) => Acl::None,
        Some(nix::libc::ENOTSUP) => Acl::Unknown(
            "its file system keeps no POSIX ACL, so another kind (NFSv4's) cannot be ruled out"
                .into(),
        ),
        _ => Acl::Unknown(format!("its ACL could not be read ({e})")),
    }
}

/// Elsewhere the ACL is not read: a group's write is then never let pass on it.
#[cfg(not(target_os = "linux"))]
pub(super) fn read(_dir: &Path) -> Acl {
    Acl::Unknown("ACLs are read on Linux only".into())
}

#[cfg(test)]
mod tests {
    use super::{Acl, Entry, other_writer, parse};

    const ME: u32 = 1000;

    /// The attribute's bytes of `entries`, each (tag, perm, id).
    fn bytes(version: u32, entries: &[(u16, u16, u32)]) -> Vec<u8> {
        let mut out = version.to_le_bytes().to_vec();
        for (tag, perm, id) in entries {
            out.extend(tag.to_le_bytes());
            out.extend(perm.to_le_bytes());
            out.extend(id.to_le_bytes());
        }
        out
    }

    const UNDEFINED: u32 = u32::MAX;

    /// `u::rwx`, `g::rwx`, then `extra`, `m::<mask>`, `o::r-x`.
    fn acl(extra: &[(u16, u16, u32)], mask: u16) -> Acl {
        let mut entries = vec![(0x01, 7, UNDEFINED), (0x04, 7, UNDEFINED)];
        entries.extend(extra);
        entries.extend([(0x10, mask, UNDEFINED), (0x20, 5, UNDEFINED)]);
        parse(&bytes(2, &entries))
    }

    #[test]
    fn a_named_user_the_acl_lets_write_is_named_with_its_fix() {
        let why = other_writer(&acl(&[(0x02, 7, 65534)], 7), ME).unwrap();
        assert!(
            why.contains("user 65534") && why.contains("setfacl -x u:65534 {dir}"),
            "{why}"
        );
    }

    #[test]
    fn a_named_group_the_acl_lets_write_is_named_with_its_fix() {
        let why = other_writer(&acl(&[(0x08, 6, 4242)], 7), ME).unwrap();
        assert!(
            why.contains("group 4242") && why.contains("setfacl -x g:4242 {dir}"),
            "{why}"
        );
    }

    #[test]
    fn a_mask_and_entries_that_let_no_one_else_write_pass() {
        assert_eq!(other_writer(&acl(&[], 7), ME), None, "the mask alone");
        assert_eq!(
            other_writer(&acl(&[(0x02, 7, ME)], 7), ME),
            None,
            "the user's own entry"
        );
        assert_eq!(
            other_writer(&acl(&[(0x02, 5, 65534)], 7), ME),
            None,
            "a named user who may only read"
        );
        assert_eq!(
            other_writer(&acl(&[(0x02, 7, 65534)], 5), ME),
            None,
            "a mask that takes the write away"
        );
        assert_eq!(other_writer(&Acl::None, ME), None, "no ACL at all");
    }

    #[test]
    fn an_acl_unreadable_or_not_understood_is_never_safe() {
        for acl in [
            Acl::Unknown("its ACL could not be read (EIO)".into()),
            parse(&bytes(3, &[])),
            parse(&[2, 0, 0]),
            parse(&[2, 0, 0, 0, 1, 0, 7]),
        ] {
            let why = other_writer(&acl, ME).unwrap();
            assert!(why.contains("setfacl -b {dir}"), "{acl:?}: {why}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn only_an_absent_attribute_says_there_is_no_acl() {
        use super::refused;
        use std::io::Error;
        assert_eq!(
            refused(&Error::from_raw_os_error(nix::libc::ENODATA)),
            Acl::None
        );
        for errno in [nix::libc::ENOTSUP, nix::libc::EIO, nix::libc::ERANGE] {
            let acl = refused(&Error::from_raw_os_error(errno));
            assert!(matches!(acl, Acl::Unknown(_)), "{errno}: {acl:?}");
        }
        let acl = refused(&Error::from_raw_os_error(nix::libc::ENOTSUP));
        assert!(
            matches!(&acl, Acl::Unknown(why) if why.contains("NFSv4")),
            "{acl:?}"
        );
    }

    #[test]
    fn the_attribute_reads_as_its_entries() {
        assert_eq!(
            parse(&bytes(2, &[(0x02, 6, 7)])),
            Acl::Entries(vec![Entry {
                tag: 2,
                perm: 6,
                id: 7
            }])
        );
    }
}
