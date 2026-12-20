use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

fn has_windows_drive_prefix(text: &str) -> bool {
    let mut chars = text.chars();
    matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some(drive), Some(':'), Some('\\')) if drive.is_ascii_alphabetic()
    )
}

/// Strip Windows `\\?\` verbatim prefixes emitted by `std::fs::canonicalize`
/// (`\\?\UNC\server\share\...` -> `\\server\share\...`, `\\?\C:\...` -> `C:\...`),
/// returning any other path unchanged.
#[must_use]
pub fn strip_windows_verbatim(path: &Path) -> PathBuf {
    let Some(text) = path.to_str() else {
        return path.to_path_buf();
    };
    let Some(rest) = text.strip_prefix(r"\\?\") else {
        return path.to_path_buf();
    };
    if let Some(unc) = rest
        .strip_prefix(r"UNC\")
        .or_else(|| rest.strip_prefix(r"unc\"))
    {
        return PathBuf::from(format!(r"\\{unc}"));
    }
    if has_windows_drive_prefix(rest) {
        return PathBuf::from(rest);
    }
    path.to_path_buf()
}

/// True when `path` contains a `.` or `..` segment either in its parsed components or in raw
/// separator-delimited segments.
#[must_use]
pub fn has_traversal_segment(path: &Path) -> bool {
    if path
        .components()
        .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return true;
    }
    path.as_os_str()
        .as_encoded_bytes()
        .split(|&b| b == b'/' || (cfg!(windows) && b == b'\\'))
        .any(|seg| seg == b"." || seg == b"..")
}

fn eq_path_segment(seg: &OsStr, expected: &str) -> bool {
    if cfg!(any(windows, target_os = "macos")) {
        seg.to_str()
            .is_some_and(|s| s.eq_ignore_ascii_case(expected))
    } else {
        seg == OsStr::new(expected)
    }
}

fn is_dot_craft_or_runs_path(path: &Path) -> bool {
    let mut prev_dot_craft = false;
    let mut last_is_dot_craft = false;
    for component in path.components() {
        if let Component::Normal(seg) = component {
            if prev_dot_craft && eq_path_segment(seg, "runs") {
                return true;
            }
            let is_dot_craft = eq_path_segment(seg, ".craft");
            prev_dot_craft = is_dot_craft;
            last_is_dot_craft = is_dot_craft;
        } else {
            prev_dot_craft = false;
            last_is_dot_craft = false;
        }
    }
    last_is_dot_craft
}

fn paths_overlap(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

fn overlaps_home_or_runs(path: &Path, home: &Path) -> bool {
    home.starts_with(path) || paths_overlap(path, &home.join(".craft").join("runs"))
}

fn canonical_overlaps_home_or_runs(path: &Path, norm_home: &Path) -> bool {
    if let Ok(ch) = std::fs::canonicalize(norm_home)
        && overlaps_home_or_runs(path, &strip_windows_verbatim(&ch))
    {
        return true;
    }
    if let Ok(cdc) = std::fs::canonicalize(norm_home.join(".craft"))
        && paths_overlap(path, &strip_windows_verbatim(&cdc).join("runs"))
    {
        return true;
    }
    if let Ok(cr) = std::fs::canonicalize(norm_home.join(".craft").join("runs"))
        && paths_overlap(path, &strip_windows_verbatim(&cr))
    {
        return true;
    }
    false
}

fn normalize_home(home: &Path) -> Option<PathBuf> {
    if !home.is_absolute() {
        return None;
    }
    if has_traversal_segment(home) {
        let canonical = std::fs::canonicalize(home).ok()?;
        Some(strip_windows_verbatim(&canonical))
    } else {
        Some(home.components().collect())
    }
}

/// True when `norm` or its canonical path `canon` points to a filesystem root, `.craft`,
/// `.craft/runs/...`, `$HOME`, an ancestor of `$HOME`, or overlaps `$HOME/.craft/runs` (including
/// through symlinked `$HOME`, `$HOME/.craft`, or `$HOME/.craft/runs`). Fails closed (`true`) when
/// `home` is `Some` and relative or contains unresolvable `.`/`..` segments.
#[must_use]
pub fn is_sensitive_dir(norm: &Path, canon: &Path, home: Option<&Path>) -> bool {
    if norm.parent().is_none() || canon.parent().is_none() {
        return true;
    }
    if is_dot_craft_or_runs_path(norm) || is_dot_craft_or_runs_path(canon) {
        return true;
    }
    let Some(h) = home else {
        return false;
    };
    let Some(norm_home) = normalize_home(h) else {
        return true;
    };
    overlaps_home_or_runs(norm, &norm_home)
        || overlaps_home_or_runs(canon, &norm_home)
        || canonical_overlaps_home_or_runs(norm, &norm_home)
        || canonical_overlaps_home_or_runs(canon, &norm_home)
}

#[cfg(unix)]
fn passwd_home() -> Option<PathBuf> {
    let user = nix::unistd::User::from_uid(nix::unistd::getuid()).ok()??;
    Some(user.dir).filter(|d| !d.as_os_str().is_empty())
}

#[cfg(not(unix))]
fn passwd_home() -> Option<PathBuf> {
    None
}

pub(crate) fn ambient_home() -> Option<PathBuf> {
    if let Some(h) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(h));
    }
    #[cfg(windows)]
    if let Some(h) = std::env::var_os("USERPROFILE").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(h));
    }
    passwd_home()
}
