//! macOS's own ACL calls (`sys/acl.h` and `membership.h` in libSystem), which `libc` does not
//! declare: a directory's extended ACL, not following a link, read entry by entry.
#![expect(
    unsafe_code,
    reason = "macOS's ACL calls have no wrapper in the standard library, libc or nix"
)]

use super::{Entry, FLAGS, Read, Who};
use nix::libc::{c_char, c_int, c_void};
use std::path::Path;

const ACL_TYPE_EXTENDED: c_int = 0x100;
const ACL_FIRST_ENTRY: c_int = 0;
const ACL_NEXT_ENTRY: c_int = -1;
const ID_TYPE_UID: c_int = 0;
const ID_TYPE_GID: c_int = 1;

unsafe extern "C" {
    fn acl_get_link_np(path: *const c_char, kind: c_int) -> *mut c_void;
    fn acl_valid(acl: *mut c_void) -> c_int;
    fn acl_get_entry(acl: *mut c_void, entry_id: c_int, entry: *mut *mut c_void) -> c_int;
    fn acl_get_tag_type(entry: *mut c_void, tag: *mut c_int) -> c_int;
    fn acl_get_permset_mask_np(entry: *mut c_void, mask: *mut u64) -> c_int;
    fn acl_get_flagset_np(obj: *mut c_void, flags: *mut *mut c_void) -> c_int;
    fn acl_get_flag_np(flags: *mut c_void, flag: c_int) -> c_int;
    fn acl_get_qualifier(entry: *mut c_void) -> *mut c_void;
    fn acl_free(obj: *mut c_void) -> c_int;
    fn mbr_uuid_to_id(uuid: *const u8, id: *mut u32, id_type: *mut c_int) -> c_int;
}

/// What `acl_get_link_np` or `acl_get_qualifier` handed over, freed with `acl_free`.
struct Owned(*mut c_void);

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: the pointer came from an ACL call that hands its caller what `acl_free` frees,
        // and is freed here once.
        unsafe { acl_free(self.0) };
    }
}

/// The extended ACL of `dir`, not following a link: none where it has none, its entries, or why
/// it could not be read.
pub(in super::super) fn read(dir: &Path) -> Read {
    use std::os::unix::ffi::OsStrExt;
    let Ok(path) = std::ffi::CString::new(dir.as_os_str().as_bytes()) else {
        return Read::Failed("its path holds a NUL byte".into());
    };
    nix::errno::Errno::clear();
    // SAFETY: `path` is a NUL-terminated C string that outlives the call.
    let acl = unsafe { acl_get_link_np(path.as_ptr(), ACL_TYPE_EXTENDED) };
    if acl.is_null() {
        let e = std::io::Error::last_os_error();
        // The call says ENOENT both of a path that is gone and of one with no ACL.
        if e.raw_os_error() == Some(nix::libc::ENOENT) && dir.symlink_metadata().is_ok() {
            return Read::None;
        }
        return Read::Failed(e.to_string());
    }
    let acl = Owned(acl);
    // SAFETY: `acl.0` is the ACL the call above handed over, live until `acl` drops.
    if unsafe { acl_valid(acl.0) } != 0 {
        return Read::Failed("the system calls what it read no ACL".into());
    }
    let mut entries = Vec::new();
    let (mut next, mut entry) = (ACL_FIRST_ENTRY, std::ptr::null_mut());
    // SAFETY: `acl.0` is live; `entry` is writable and is set to an entry the ACL owns.
    while unsafe { acl_get_entry(acl.0, next, &raw mut entry) } == 0 {
        next = ACL_NEXT_ENTRY;
        match entry_of(entry) {
            Ok(e) => entries.push(e),
            Err(why) => return Read::Failed(why),
        }
    }
    Read::Entries(entries)
}

/// One entry, `entry` an entry of a live ACL.
fn entry_of(entry: *mut c_void) -> Result<Entry, String> {
    let mut tag = 0;
    // SAFETY: `entry` is an entry of a live ACL; `tag` is writable.
    if unsafe { acl_get_tag_type(entry, &raw mut tag) } != 0 {
        return Err("an entry's kind could not be read".into());
    }
    let mut perms = 0_u64;
    // SAFETY: as above; `perms` is writable.
    if unsafe { acl_get_permset_mask_np(entry, &raw mut perms) } != 0 {
        return Err("an entry's rights could not be read".into());
    }
    Ok(Entry {
        tag,
        who: holder(entry)?,
        perms,
        flags: flags(entry)?,
    })
}

/// The inheritance flags of `entry`, an entry of a live ACL.
fn flags(entry: *mut c_void) -> Result<u32, String> {
    let mut set = std::ptr::null_mut();
    // SAFETY: `entry` is an entry of a live ACL; `set` is writable and is set into the entry.
    if unsafe { acl_get_flagset_np(entry, &raw mut set) } != 0 {
        return Err("an entry's flags could not be read".into());
    }
    let mut flags = 0;
    for (bit, name) in FLAGS {
        let flag = c_int::try_from(bit).map_err(|e| format!("{name}: {e}"))?;
        // SAFETY: `set` is the live entry's flag set.
        match unsafe { acl_get_flag_np(set, flag) } {
            0 => {}
            1 => flags |= bit,
            _ => return Err(format!("an entry's flag {name} could not be read")),
        }
    }
    Ok(flags)
}

/// Whom `entry`, an entry of a live ACL, speaks for.
fn holder(entry: *mut c_void) -> Result<Who, String> {
    // SAFETY: `entry` is an entry of a live ACL.
    let uuid = unsafe { acl_get_qualifier(entry) };
    if uuid.is_null() {
        return Err("an entry's holder could not be read".into());
    }
    let uuid = Owned(uuid);
    let (mut id, mut kind) = (0_u32, -1);
    // SAFETY: `uuid.0` is the 16-byte `guid_t` the call above copied out; `id` and `kind` are
    // writable.
    let found = unsafe { mbr_uuid_to_id(uuid.0.cast(), &raw mut id, &raw mut kind) };
    Ok(match (found, kind) {
        (0, ID_TYPE_UID) => Who::User(
            id,
            nix::unistd::User::from_uid(nix::unistd::Uid::from_raw(id))
                .ok()
                .flatten()
                .map(|u| u.name),
        ),
        (0, ID_TYPE_GID) => Who::Group(
            id,
            nix::unistd::Group::from_gid(nix::unistd::Gid::from_raw(id))
                .ok()
                .flatten()
                .map(|g| g.name),
        ),
        _ => Who::Unknown,
    })
}

#[cfg(test)]
mod tests;
