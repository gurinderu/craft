//! A working-tree file the survey reads: never through a symlink at its end, never waiting on a
//! FIFO or a device, never past a byte bound — as the rubric's files are read.

use std::io::Read;
use std::path::Path;

/// How many bytes a manifest may hold.
pub(super) const MANIFEST_MAX: u64 = 1 << 20;

/// How many bytes a source file may hold.
pub(super) const SOURCE_MAX: u64 = 8 << 20;

/// The text at `path`, `None` when nothing is there, or why it was refused.
pub(super) fn bounded(path: &Path, max: u64) -> Result<Option<String>, String> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use nix::fcntl::OFlag;
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags((OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK).bits());
    }
    let file = match options.open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("did not open ({e})")),
    };
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return Err("is not a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("did not read ({e})"))?;
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > max {
        return Err(format!("is over {max} bytes"));
    }
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|e| format!("is not UTF-8 text ({e})"))
}
