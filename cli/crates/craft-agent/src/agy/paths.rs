use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf};

const CASE_INSENSITIVE_PATHS: bool = cfg!(any(windows, target_os = "macos"));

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

fn eq_os_str(a: &OsStr, b: &OsStr, case_insensitive: bool) -> bool {
    if case_insensitive {
        match (a.to_str(), b.to_str()) {
            (Some(sa), Some(sb)) => sa.eq_ignore_ascii_case(sb),
            _ => a == b,
        }
    } else {
        a == b
    }
}

fn eq_path_segment(seg: &OsStr, expected: &str, case_insensitive: bool) -> bool {
    eq_os_str(seg, OsStr::new(expected), case_insensitive)
}

fn components_equal(a: Component<'_>, b: Component<'_>, case_insensitive: bool) -> bool {
    match (a, b) {
        (Component::Prefix(pa), Component::Prefix(pb)) => {
            eq_os_str(pa.as_os_str(), pb.as_os_str(), case_insensitive)
        }
        (Component::RootDir, Component::RootDir)
        | (Component::CurDir, Component::CurDir)
        | (Component::ParentDir, Component::ParentDir) => true,
        (Component::Normal(sa), Component::Normal(sb)) => eq_os_str(sa, sb, case_insensitive),
        _ => false,
    }
}

pub(super) fn path_starts_with(path: &Path, base: &Path, case_insensitive: bool) -> bool {
    if !case_insensitive {
        return path.starts_with(base);
    }
    let mut path_iter = path.components();
    for base_comp in base.components() {
        let Some(path_comp) = path_iter.next() else {
            return false;
        };
        if !components_equal(path_comp, base_comp, true) {
            return false;
        }
    }
    true
}

pub(super) fn is_dot_craft_or_runs_path(path: &Path, case_insensitive: bool) -> bool {
    let mut prev_dot_craft = false;
    let mut last_is_dot_craft = false;
    for component in path.components() {
        if let Component::Normal(seg) = component {
            if prev_dot_craft && eq_path_segment(seg, "runs", case_insensitive) {
                return true;
            }
            let is_dot_craft = eq_path_segment(seg, ".craft", case_insensitive);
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
    path_starts_with(a, b, CASE_INSENSITIVE_PATHS) || path_starts_with(b, a, CASE_INSENSITIVE_PATHS)
}

fn overlaps_home_or_runs(path: &Path, home: &Path) -> bool {
    path_starts_with(home, path, CASE_INSENSITIVE_PATHS)
        || paths_overlap(path, &home.join(".craft").join("runs"))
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

fn lexical_collapse(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    let mut normals = 0usize;
    for component in path.components() {
        match component {
            Component::Prefix(_) | Component::RootDir => out.push(component),
            Component::CurDir => {}
            Component::ParentDir => {
                if normals > 0 {
                    out.pop();
                    normals -= 1;
                }
            }
            Component::Normal(seg) => {
                out.push(seg);
                normals += 1;
            }
        }
    }
    out
}

fn normalize_home(home: &Path) -> Option<Vec<PathBuf>> {
    if !home.is_absolute() {
        return None;
    }
    let stripped = strip_windows_verbatim(home);
    if has_traversal_segment(home) {
        let canonical = strip_windows_verbatim(&std::fs::canonicalize(home).ok()?);
        let lexical = lexical_collapse(&stripped);
        if lexical == canonical {
            Some(vec![canonical])
        } else {
            Some(vec![lexical, canonical])
        }
    } else {
        Some(vec![stripped.components().collect()])
    }
}

/// True when `norm` or `canon` is a sensitive directory or overlaps `$HOME` or `$HOME/.craft/runs`.
///
/// Rejects filesystem roots, `.craft`, `.craft/runs/...`, `$HOME`, ancestors of `$HOME`, and paths
/// overlapping `$HOME/.craft/runs` (including through symlinked `$HOME`, `$HOME/.craft`, or
/// `$HOME/.craft/runs`). Fails closed (`true`) when `home` is `Some` and relative or contains
/// unresolvable `.`/`..` segments.
#[must_use]
pub fn is_sensitive_dir(norm: &Path, canon: &Path, home: Option<&Path>) -> bool {
    if norm.parent().is_none() || canon.parent().is_none() {
        return true;
    }
    if is_dot_craft_or_runs_path(norm, CASE_INSENSITIVE_PATHS)
        || is_dot_craft_or_runs_path(canon, CASE_INSENSITIVE_PATHS)
    {
        return true;
    }
    let Some(h) = home else {
        return false;
    };
    let Some(homes) = normalize_home(h) else {
        return true;
    };
    homes.iter().any(|norm_home| {
        overlaps_home_or_runs(norm, norm_home)
            || overlaps_home_or_runs(canon, norm_home)
            || canonical_overlaps_home_or_runs(norm, norm_home)
            || canonical_overlaps_home_or_runs(canon, norm_home)
    })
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

pub(super) fn ambient_home() -> Option<PathBuf> {
    if let Some(h) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(h));
    }
    #[cfg(windows)]
    if let Some(h) = std::env::var_os("USERPROFILE").filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(h));
    }
    passwd_home()
}
