//! The example crate written out and checked: the manifest and lock copied into a scratch directory, one test target
//! per block, `cargo check --tests --locked` over them on the cli/ toolchain, and its JSON messages read back.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::diags::{Checked, read};

/// The committed crate: its manifest and lock.
pub const CRATE: &str = "cli/xtask/skill-examples";

/// One block's test target.
pub struct Target {
    pub name: String,
    pub text: String,
}

/// Writes `text` at `path` unless it already holds it: an untouched file keeps cargo's cached result.
pub fn put(path: &Path, text: &str) -> io::Result<()> {
    if fs::read_to_string(path).is_ok_and(|had| had == text) {
        return Ok(());
    }
    fs::write(path, text)
}

/// The scratch crate at `dir`: the committed manifest and lock, an empty lib, `targets` as `tests/<name>.rs`, and no
/// test file a block no longer gives.
pub fn lay(root: &Path, dir: &Path, targets: &[Target]) -> io::Result<()> {
    // A relative directory would land the crate, and its removals, wherever the process happens to run.
    if !dir.is_absolute() {
        return Err(io::Error::other(format!(
            "the example crate's directory {} is not absolute",
            dir.display()
        )));
    }
    let tests = dir.join("tests");
    fs::create_dir_all(&tests)?;
    for file in ["Cargo.toml", "Cargo.lock"] {
        let from = root.join(CRATE).join(file);
        let text = fs::read_to_string(&from)
            .map_err(|e| io::Error::new(e.kind(), format!("{}: {e}", from.display())))?;
        put(&dir.join(file), &text)?;
    }
    put(&dir.join("lib.rs"), "")?;
    let names: BTreeSet<String> = targets.iter().map(|t| format!("{}.rs", t.name)).collect();
    for entry in fs::read_dir(&tests)? {
        let entry = entry?;
        if !names.contains(&entry.file_name().to_string_lossy().into_owned()) {
            let path = entry.path();
            if path.is_dir() {
                fs::remove_dir_all(path)?;
            } else {
                fs::remove_file(path)?;
            }
        }
    }
    targets
        .iter()
        .try_for_each(|t| put(&tests.join(format!("{}.rs", t.name)), &t.text))
}

/// The crates a manifest's `[dependencies]` names, as code spells them (`tokio-util` is `tokio_util`), with the
/// standard library's.
pub fn roots(manifest: &str) -> BTreeSet<String> {
    let mut out: BTreeSet<String> = ["std", "core", "alloc"].map(str::to_owned).into();
    let mut in_deps = false;
    for line in manifest.lines().map(str::trim) {
        if line.starts_with('[') {
            in_deps = line == "[dependencies]";
        } else if let Some((key, _)) = line
            .split_once('=')
            .filter(|_| in_deps && !line.starts_with('#'))
        {
            out.insert(key.trim().replace('-', "_"));
        }
    }
    out
}

/// The scratch directory, in the checkout's own cli/target whatever target directory cargo was given: the checkout
/// it checks is the one it writes beside.
pub fn scratch(root: &Path) -> PathBuf {
    root.join("cli/target/skill-examples")
}

/// Lays the crate at `dir` and checks it; what the compiler said, and cargo's stderr when it failed.
pub fn check(root: &Path, dir: &Path, targets: &[Target]) -> io::Result<(Checked, Option<String>)> {
    lay(root, dir, targets)?;
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"));
    let ran = Command::new(cargo)
        // --keep-going: one failing block must not keep cargo from the others.
        .args([
            "check",
            "--tests",
            "--keep-going",
            "--locked",
            "--message-format=json",
            "--manifest-path",
        ])
        .arg(dir.join("Cargo.toml"))
        .arg("--target-dir")
        .arg(dir.join("target"))
        // The cli/ toolchain: $CARGO is the cargo `cargo xtask` runs under, which rustup or the dev shell chose by
        // cli/rust-toolchain.toml; a plain `cargo` from here makes rustup read the same file.
        .current_dir(root.join("cli"))
        // Lints are not what this checks; an example's warnings would only bury its errors.
        .env("RUSTFLAGS", "-A warnings")
        .env_remove("CARGO_TARGET_DIR")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .output()?;
    let failed = (!ran.status.success()).then(|| String::from_utf8_lossy(&ran.stderr).into_owned());
    let mut checked = read(&String::from_utf8_lossy(&ran.stdout));
    checked.roots = roots(&fs::read_to_string(dir.join("Cargo.toml"))?);
    Ok((checked, failed))
}
