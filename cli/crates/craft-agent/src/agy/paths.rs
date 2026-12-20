use std::ffi::OsString;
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

fn is_safe_source_segment(seg: &str) -> bool {
    !seg.is_empty()
        && seg != "."
        && seg != ".."
        && seg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '-'))
}

fn is_valid_source_rev(rev: &str) -> bool {
    let mut chars = rev.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if rev.len() > 128 || !first.is_ascii_alphanumeric() {
        return false;
    }
    let safe = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '+' | '~' | '-');
    chars.all(safe)
        && !rev.contains("..")
        && !rev.contains("~~")
        && !rev.ends_with('~')
        && !rev.ends_with(".lock")
}

fn is_prepared_source_leaf(seg: &str) -> bool {
    let Some((name_and_hash, rev)) = seg.split_once('@') else {
        return false;
    };
    let Some((name, hash)) = name_and_hash.rsplit_once('.') else {
        return false;
    };
    is_safe_source_segment(name)
        && hash.len() == 12
        && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        && is_valid_source_rev(rev)
}

fn is_prepared_source_tail(rel: &Path) -> bool {
    let mut segs = Vec::new();
    for comp in rel.components() {
        let Component::Normal(s) = comp else {
            return false;
        };
        let Some(text) = s.to_str() else {
            return false;
        };
        segs.push(text);
    }
    let Some((leaf, parents)) = segs.split_last() else {
        return false;
    };
    !parents.is_empty()
        && parents.iter().all(|s| is_safe_source_segment(s))
        && is_prepared_source_leaf(leaf)
}

fn valid_sources_root(raw: &Path) -> Option<(PathBuf, PathBuf)> {
    if !raw.is_absolute() || has_traversal_segment(raw) {
        return None;
    }
    // Strip trailing separators so POSIX `lstat` (`symlink_metadata`) never follows a symlink leaf.
    let norm: PathBuf = strip_windows_verbatim(raw).components().collect();
    norm.parent()?;
    if !std::fs::symlink_metadata(&norm).is_ok_and(|m| m.file_type().is_dir()) {
        return None;
    }
    let canon_root = strip_windows_verbatim(&std::fs::canonicalize(&norm).ok()?);
    canon_root.parent()?;
    Some((norm, canon_root))
}

fn all_segments_real_dirs(base: &Path, rel: &Path) -> bool {
    let mut cur = base.to_path_buf();
    for comp in rel.components() {
        let Component::Normal(seg) = comp else {
            return false;
        };
        cur.push(seg);
        if !std::fs::symlink_metadata(&cur).is_ok_and(|m| m.file_type().is_dir()) {
            return false;
        }
    }
    true
}

fn normal_component_eq_ascii_ci(a: Component<'_>, b: Component<'_>) -> bool {
    let (Component::Normal(sa), Component::Normal(sb)) = (a, b) else {
        return false;
    };
    match (sa.to_str(), sb.to_str()) {
        (Some(ta), Some(tb)) => ta.eq_ignore_ascii_case(tb),
        _ => sa == sb,
    }
}

pub(super) fn relative_tails_match_with_case(
    rel_norm: &Path,
    rel_canon: &Path,
    case_insensitive: bool,
) -> bool {
    if !case_insensitive {
        return rel_norm == rel_canon;
    }
    if !is_prepared_source_tail(rel_canon) {
        return false;
    }
    let mut a = rel_norm.components();
    let mut b = rel_canon.components();
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(ca), Some(cb)) if normal_component_eq_ascii_ci(ca, cb) => {}
            _ => return false,
        }
    }
}

fn relative_tails_match(rel_norm: &Path, rel_canon: &Path) -> bool {
    relative_tails_match_with_case(
        rel_norm,
        rel_canon,
        cfg!(any(target_os = "macos", target_os = "windows")),
    )
}

/// Validate `candidate` as a prepared external source directory strictly beneath `sources_root`
/// (`<sources_root>/<host>/.../<safe-name>.<12-lowercase-hex>@<valid-rev>`), returning its
/// canonical path when `sources_root` and every segment beneath it are real non-symlink
/// directories and canonicalization preserves the relative path (matching ASCII case-insensitively
/// on macOS/Windows case-preserving volumes).
#[must_use]
pub fn valid_prepared_source_dir(candidate: &Path, sources_root: &Path) -> Option<PathBuf> {
    let (root, canon_root) = valid_sources_root(sources_root)?;
    if !candidate.is_absolute() || has_traversal_segment(candidate) {
        return None;
    }
    let norm: PathBuf = strip_windows_verbatim(candidate).components().collect();
    let (matched_base, rel_norm) = if let Ok(r) = norm.strip_prefix(&root) {
        (&root, r)
    } else if let Ok(r) = norm.strip_prefix(&canon_root) {
        (&canon_root, r)
    } else {
        return None;
    };
    if !is_prepared_source_tail(rel_norm) || !all_segments_real_dirs(matched_base, rel_norm) {
        return None;
    }
    let canon_dir = strip_windows_verbatim(&std::fs::canonicalize(&norm).ok()?);
    canon_dir.to_str()?;
    let rel_canon = canon_dir.strip_prefix(&canon_root).ok()?;
    relative_tails_match(rel_norm, rel_canon).then_some(canon_dir)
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

pub(super) fn ambient_home_from(
    home_env: Option<OsString>,
    userprofile_env: Option<OsString>,
    windows: bool,
    passwd: impl FnOnce() -> Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(h) = home_env.filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(h));
    }
    if windows {
        return userprofile_env.filter(|h| !h.is_empty()).map(PathBuf::from);
    }
    passwd()
}

pub(super) fn resolve_sources_root_from(
    env_sources: Option<OsString>,
    home: Option<PathBuf>,
) -> Option<PathBuf> {
    if let Some(dir) = env_sources.filter(|s| !s.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    home.filter(|h| !h.as_os_str().is_empty())
        .map(|h| h.join(".craft").join("sources"))
}

/// Resolve the single trusted sources cache root: `CRAFT_SOURCES_DIR` when set and non-empty,
/// otherwise `<home>/.craft/sources`, or `None` when neither is known.
#[must_use]
pub fn resolve_sources_root() -> Option<PathBuf> {
    let home = ambient_home_from(
        std::env::var_os("HOME"),
        std::env::var_os("USERPROFILE"),
        cfg!(windows),
        passwd_home,
    );
    resolve_sources_root_from(std::env::var_os("CRAFT_SOURCES_DIR"), home)
}
