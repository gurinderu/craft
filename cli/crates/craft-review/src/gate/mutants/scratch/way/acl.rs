//! A directory's ACLs (realm @nick/craft, node #653), read where its mode cannot say who may
//! write it. Its POSIX access ACL: with one the mode's group bits are the ACL's mask, so a named
//! user or group the ACL lets write hides behind a group the mode shows as the user's own — read
//! from the `system.posix_acl_access` extended attribute in its documented binary form (Linux's
//! `acl_xattr.h`: a little-endian version 2, then 8-byte entries of tag, permissions and id).
//! Its `NFSv4` ACL (`system.nfs4_acl`), whose entries no mode bit bounds: not read, only asked
//! for — a directory that carries one is never judged safe. Both through `lgetxattr` from `nix`'s
//! `libc` — no `getfacl`, which many hosts lack — and fail-safe: an attribute that cannot be read,
//! or is not in that form, says the directory is not known safe.

use std::path::Path;

/// What a directory's access ACL is.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Acl {
    /// It has none beyond its mode.
    None,
    /// Its entries, in the attribute's order.
    Entries(Vec<Entry>),
    /// Its file system keeps no POSIX ACL (vfat, NFS): who else may write it cannot be told.
    Unsupported,
    /// It could not be read, or not understood: why.
    Unknown(String),
}

/// What reading an extended attribute came to.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(
    not(any(target_os = "linux", test)),
    expect(
        dead_code,
        reason = "only Linux reads an attribute; elsewhere every read fails"
    )
)]
pub(super) enum Xattr {
    /// The file has no such attribute.
    Absent,
    /// Its file system keeps no attribute of that name.
    Unsupported,
    Value(Vec<u8>),
    /// It could not be read: why.
    Failed(String),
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
        Acl::Unsupported => {
            return Some(
                "lets its group write it, and its file system keeps no POSIX ACL, so who else may write it cannot be judged (run `chmod g-w {dir}` to close it)"
                    .into(),
            );
        }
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

/// The POSIX access ACL that `read` of `system.posix_acl_access` gave.
pub(super) fn posix(read: Xattr) -> Acl {
    match read {
        Xattr::Absent => Acl::None,
        Xattr::Unsupported => Acl::Unsupported,
        Xattr::Value(bytes) => parse(&bytes),
        Xattr::Failed(why) => Acl::Unknown(format!("its ACL could not be read ({why})")),
    }
}

/// What `read` of `system.nfs4_acl` says against a directory, over `{dir}`: one that carries an
/// `NFSv4` ACL, or whose attribute cannot be read, is not judged safe; none says nothing.
#[cfg(any(not(target_os = "macos"), test))]
pub(super) fn nfs4(read: Xattr) -> Option<String> {
    match read {
        Xattr::Absent | Xattr::Unsupported => None,
        Xattr::Value(_) => Some(
            "carries an NFSv4 ACL, which craft does not read, so who else may write it cannot be judged (drop its entries for others with `nfs4_setfacl`, or keep HOME on a file system without them)"
                .into(),
        ),
        Xattr::Failed(why) => Some(format!(
            "may carry an NFSv4 ACL, which could not be asked for ({why}), so who else may write it cannot be judged"
        )),
    }
}

/// The POSIX access ACL of `dir`, not following a link.
pub(super) fn read(dir: &Path) -> Acl {
    posix(xattr(dir, c"system.posix_acl_access"))
}

/// What `dir`'s `NFSv4` ACL says against it ([`nfs4`]); macOS's ACLs are read apart
/// ([`super::extended`]).
#[cfg(not(target_os = "macos"))]
pub(super) fn nfs4_of(dir: &Path) -> Option<String> {
    nfs4(xattr(dir, c"system.nfs4_acl"))
}

/// The extended attribute `name` of `dir`, not following a link.
#[cfg(target_os = "linux")]
fn xattr(dir: &Path, name: &std::ffi::CStr) -> Xattr {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return Xattr::Failed("its path holds a NUL byte".into());
    };
    let mut buf = vec![0_u8; 4096];
    #[expect(
        unsafe_code,
        reason = "lgetxattr has no safe wrapper in the standard library or nix"
    )]
    // SAFETY: `path` and `name` are NUL-terminated C strings that outlive the call, and `buf`
    // is writable for `buf.len()` bytes, the size the call is given.
    let n = unsafe {
        nix::libc::lgetxattr(
            path.as_ptr(),
            name.as_ptr(),
            buf.as_mut_ptr().cast(),
            buf.len(),
        )
    };
    let Ok(n) = usize::try_from(n) else {
        return failed(&std::io::Error::last_os_error());
    };
    buf.truncate(n);
    Xattr::Value(buf)
}

/// What a failed read says: absent (`ENODATA`), a file system that keeps no such attribute
/// (`ENOTSUP`), or a read that did not happen.
#[cfg(target_os = "linux")]
fn failed(e: &std::io::Error) -> Xattr {
    match e.raw_os_error() {
        Some(nix::libc::ENODATA) => Xattr::Absent,
        Some(nix::libc::ENOTSUP) => Xattr::Unsupported,
        _ => Xattr::Failed(e.to_string()),
    }
}

/// Elsewhere no attribute is read: a directory its private group may write is not judged safe
/// there, nor, but on macOS, whose own ACLs are read apart ([`super::extended`]), any directory.
#[cfg(not(target_os = "linux"))]
fn xattr(_dir: &Path, _name: &std::ffi::CStr) -> Xattr {
    Xattr::Failed("craft reads directory ACLs on Linux only".into())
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
    fn a_failed_read_is_told_apart_by_its_cause() {
        use super::{Xattr, failed};
        use std::io::Error;
        assert_eq!(
            failed(&Error::from_raw_os_error(nix::libc::ENODATA)),
            Xattr::Absent
        );
        assert_eq!(
            failed(&Error::from_raw_os_error(nix::libc::ENOTSUP)),
            Xattr::Unsupported
        );
        for errno in [nix::libc::EIO, nix::libc::ERANGE] {
            let read = failed(&Error::from_raw_os_error(errno));
            assert!(matches!(read, Xattr::Failed(_)), "{errno}: {read:?}");
        }
    }

    #[test]
    fn only_an_absent_attribute_says_there_is_no_posix_acl() {
        use super::{Xattr, posix};
        assert_eq!(posix(Xattr::Absent), Acl::None);
        assert_eq!(posix(Xattr::Unsupported), Acl::Unsupported);
        assert!(matches!(
            posix(Xattr::Failed("EIO".into())),
            Acl::Unknown(_)
        ));
        assert_eq!(posix(Xattr::Value(bytes(2, &[]))), Acl::Entries(vec![]));
    }

    #[test]
    fn a_file_system_with_no_posix_acl_is_named_as_the_cause_not_setfacl() {
        let why = other_writer(&Acl::Unsupported, ME).unwrap();
        assert!(
            why.contains("keeps no POSIX ACL")
                && why.contains("cannot be judged")
                && why.contains("chmod g-w {dir}")
                && !why.contains("setfacl"),
            "{why}"
        );
    }

    #[test]
    fn an_nfs4_acl_or_one_that_cannot_be_asked_for_is_never_safe() {
        use super::{Xattr, nfs4};
        assert_eq!(nfs4(Xattr::Absent), None, "ENODATA: none");
        assert_eq!(nfs4(Xattr::Unsupported), None, "ENOTSUP: none there");
        let present = nfs4(Xattr::Value(vec![0, 0, 0, 1])).unwrap();
        assert!(
            present.contains("NFSv4 ACL") && present.contains("cannot be judged"),
            "{present}"
        );
        let failed = nfs4(Xattr::Failed("EIO".into())).unwrap();
        assert!(failed.contains("could not be asked for (EIO)"), "{failed}");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_directory_whose_nfs4_acl_cannot_be_asked_for_is_not_judged_safe() {
        let why = super::nfs4_of(std::path::Path::new("/nonexistent/craft-dir")).unwrap();
        assert!(why.contains("could not be asked for"), "{why}");
        let here = tempfile::tempdir().unwrap();
        assert_eq!(
            super::nfs4_of(here.path()),
            None,
            "a local file system keeps none"
        );
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    #[test]
    fn elsewhere_no_directory_is_judged_safe() {
        let here = tempfile::tempdir().unwrap();
        assert!(super::nfs4_of(here.path()).is_some());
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
