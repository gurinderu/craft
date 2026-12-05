//! The built binary as the fetcher lays it out, with no craft plugin above it: a test of what a
//! binary run by hand from craft's cache finds runs this copy.
#![expect(
    clippy::unwrap_used,
    reason = "the fixture fails the test loudly, like the tests it serves"
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The built binary copied to `dir/cache/bin/9.9.9/craft`. A `cp` child makes the copy, so no write
/// handle of this process leaks into another test's child (the reason is in `craft_root.rs`).
pub fn fetched(dir: &Path) -> PathBuf {
    let bin = dir.join("cache/bin/9.9.9/craft");
    std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
    let ok = Command::new("cp")
        .arg(env!("CARGO_BIN_EXE_craft"))
        .arg(&bin)
        .status()
        .unwrap();
    assert!(ok.success(), "cp of the built binary");
    std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
    bin
}
