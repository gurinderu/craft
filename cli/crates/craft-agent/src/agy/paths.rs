use std::ffi::{OsStr, OsString};
use std::path::{Component, Components, Path, PathBuf};

pub(super) const CASE_INSENSITIVE_PATHS: bool = cfg!(any(windows, target_os = "macos"));

const SENSITIVE_HOME_SUBDIRS: &[&str] = &[".ssh", ".aws", ".gnupg", ".kube", ".config"];

const SENSITIVE_SYSTEM_ROOTS: &[&str] = &[
    "/etc",
    "/private/etc",
    "/proc",
    "/sys",
    "/dev",
    "/run",
    "/private/var/run",
    "/var/log",
    "/private/var/log",
    "/boot",
    "/System",
    "/Library",
    "/private/var/db",
];

const SENSITIVE_HOME_CONTAINERS: &[&str] = &["/home", "/Users", "/var/home"];

const SENSITIVE_ROOT_HOMES: &[&str] = &["/root", "/private/var/root"];

const WINDOWS_SENSITIVE_SUBTREES: &[&str] = &["windows", "programdata"];

const WINDOWS_HOME_CONTAINERS: &[&str] = &["users"];

const SENSITIVE_CRAFT_SUBDIRS: &[&str] = &["runs", "projects", "worktrees"];

#[derive(Clone, Copy)]
pub(super) enum CraftRule {
    /// `--add-dir` read target: under `.craft`, only `.craft/sources/<host>/.../<leaf>`
    /// (depth >= 2, safe normal segments, canonical prepared-source leaf).
    ReadDir,
    /// Sources cache root (`CRAFT_SOURCES_DIR` / `~/.craft/sources`): under `.craft`,
    /// `.craft/sources` and its subdirectories are permitted.
    CacheRoot,
}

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

fn components_slice_equal(
    a: &[Component<'_>],
    b: &[Component<'_>],
    case_insensitive: bool,
) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(&ca, &cb)| components_equal(ca, cb, case_insensitive))
}

fn tail_after_prefix<'a>(
    path: &'a Path,
    prefix: &Path,
    case_insensitive: bool,
) -> Option<Vec<Component<'a>>> {
    let mut path_iter = path.components();
    for base_comp in prefix.components() {
        let path_comp = path_iter.next()?;
        if !components_equal(path_comp, base_comp, case_insensitive) {
            return None;
        }
    }
    Some(path_iter.collect())
}

pub(super) fn path_starts_with(path: &Path, base: &Path, case_insensitive: bool) -> bool {
    if !case_insensitive {
        return path.starts_with(base);
    }
    tail_after_prefix(path, base, true).is_some()
}

fn paths_overlap(a: &Path, b: &Path, case_insensitive: bool) -> bool {
    path_starts_with(a, b, case_insensitive) || path_starts_with(b, a, case_insensitive)
}

pub(super) fn paths_equal_with_case(a: &Path, b: &Path, case_insensitive: bool) -> bool {
    if !case_insensitive {
        return a == b;
    }
    let mut ai = a.components();
    let mut bi = b.components();
    loop {
        match (ai.next(), bi.next()) {
            (Some(ca), Some(cb)) if components_equal(ca, cb, true) => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

/// True when `a` and `b` match component-for-component (ASCII case-insensitively on macOS and
/// Windows, exact elsewhere).
#[must_use]
pub fn paths_equal(a: &Path, b: &Path) -> bool {
    paths_equal_with_case(a, b, CASE_INSENSITIVE_PATHS)
}

fn is_sensitive_windows_tail(first: &str, second: Option<&str>, third: Option<&str>) -> bool {
    if WINDOWS_SENSITIVE_SUBTREES
        .iter()
        .any(|root| first.eq_ignore_ascii_case(root))
    {
        return true;
    }
    if WINDOWS_HOME_CONTAINERS
        .iter()
        .any(|root| first.eq_ignore_ascii_case(root))
    {
        return match (second, third) {
            (None, _) | (Some(_), None) => true,
            (Some(_user), Some(subdir)) => SENSITIVE_HOME_SUBDIRS
                .iter()
                .any(|s| subdir.eq_ignore_ascii_case(s)),
        };
    }
    false
}

fn strip_unc_host_and_share(rest: &str) -> Option<&str> {
    let (host, after_host) = rest.split_once(['\\', '/'])?;
    if host.is_empty() || host == "?" || host == "." {
        return None;
    }
    match after_host.split_once(['\\', '/']) {
        Some((share, tail)) if !share.is_empty() => Some(tail),
        None if !after_host.is_empty() => Some(""),
        _ => None,
    }
}

fn strip_verbatim_unc_prefix(verbatim: &str) -> Option<&str> {
    let (prefix, rest) = verbatim.split_once(['\\', '/'])?;
    prefix.eq_ignore_ascii_case("unc").then_some(rest)
}

fn windows_drive_tail(text: &str) -> Option<&str> {
    let mut chars = text.chars();
    let is_drive = matches!(
        (chars.next(), chars.next(), chars.next()),
        (Some(drive), Some(':'), Some('\\' | '/')) if drive.is_ascii_alphabetic()
    );
    is_drive.then_some(chars.as_str())
}

fn windows_str_after_root(text: &str) -> Option<&str> {
    if let Some(verbatim) = text.strip_prefix(r"\\?\") {
        if let Some(unc) = strip_verbatim_unc_prefix(verbatim) {
            return strip_unc_host_and_share(unc);
        }
        return windows_drive_tail(verbatim);
    }
    if let Some(unc) = text.strip_prefix(r"\\") {
        return strip_unc_host_and_share(unc);
    }
    windows_drive_tail(text)
}

fn is_sensitive_windows_str(text: &str) -> bool {
    let Some(rest) = windows_str_after_root(text) else {
        return false;
    };
    let mut segs = rest
        .split(['\\', '/'])
        .filter(|s| !s.is_empty() && *s != ".");
    match segs.next() {
        None => true,
        Some(first) => {
            let second = segs.next();
            let third = second.and_then(|_| segs.next());
            is_sensitive_windows_tail(first, second, third)
        }
    }
}

fn next_normal_str<'a>(comps: &mut Components<'a>) -> Option<&'a str> {
    match comps.next() {
        Some(Component::Normal(seg)) => seg.to_str(),
        _ => None,
    }
}

fn is_sensitive_windows_dir(path: &Path) -> bool {
    let mut comps = path.components();
    if let Some(Component::Prefix(_)) = comps.next()
        && matches!(comps.next(), Some(Component::RootDir))
    {
        return match comps.next() {
            None => true,
            Some(Component::Normal(seg)) => seg.to_str().is_some_and(|first| {
                let second = next_normal_str(&mut comps);
                let third = second.and_then(|_| next_normal_str(&mut comps));
                is_sensitive_windows_tail(first, second, third)
            }),
            Some(_) => false,
        };
    }
    path.to_str().is_some_and(is_sensitive_windows_str)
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

fn is_prepared_source_tail(rest: &[Component<'_>]) -> bool {
    let Some((last, parents)) = rest.split_last() else {
        return false;
    };
    if parents.is_empty() {
        return false;
    }
    let parents_ok = parents.iter().all(|c| {
        if let Component::Normal(s) = c {
            s.to_str().is_some_and(is_safe_source_segment)
        } else {
            false
        }
    });
    let leaf_ok = if let Component::Normal(s) = last {
        s.to_str().is_some_and(is_prepared_source_leaf)
    } else {
        false
    };
    parents_ok && leaf_ok
}

fn is_allowed_sources_tail(rest: &[Component<'_>], rule: CraftRule) -> bool {
    match rule {
        CraftRule::CacheRoot => rest.iter().all(|c| matches!(c, Component::Normal(_))),
        CraftRule::ReadDir => is_prepared_source_tail(rest),
    }
}

fn is_allowed_dot_craft_tail(
    tail: &[Component<'_>],
    case_insensitive: bool,
    rule: CraftRule,
) -> bool {
    let Some((Component::Normal(first), rest)) = tail.split_first() else {
        return false;
    };
    eq_path_segment(first, "sources", case_insensitive) && is_allowed_sources_tail(rest, rule)
}

pub(super) fn is_sensitive_dot_craft_path(
    path: &Path,
    case_insensitive: bool,
    rule: CraftRule,
) -> bool {
    let comps: Vec<Component<'_>> = path.components().collect();
    for (i, comp) in comps.iter().enumerate() {
        let tail = comps.get(i + 1..).unwrap_or(&[]);
        if let Component::Normal(seg) = comp
            && eq_path_segment(seg, ".craft", case_insensitive)
            && !is_allowed_dot_craft_tail(tail, case_insensitive, rule)
        {
            return true;
        }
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

struct ExpandedPath {
    targets: Vec<PathBuf>,
    ancestors: Vec<PathBuf>,
}

fn push_unique_path(list: &mut Vec<PathBuf>, path: PathBuf) {
    if !list.contains(&path) {
        list.push(path);
    }
}

fn expand_path_ancestors(norm: &Path) -> ExpandedPath {
    let mut targets = vec![norm.to_path_buf()];
    let mut ancestors = Vec::new();
    let mut found_deepest_proper = false;
    for anc in norm.ancestors() {
        let Ok(raw_canon) = std::fs::canonicalize(anc) else {
            continue;
        };
        let canon_anc = strip_windows_verbatim(&raw_canon);
        if anc == norm {
            push_unique_path(&mut targets, canon_anc);
        } else {
            if !found_deepest_proper {
                found_deepest_proper = true;
                if let Ok(rel) = norm.strip_prefix(anc) {
                    push_unique_path(&mut targets, canon_anc.join(rel));
                }
            }
            push_unique_path(&mut ancestors, canon_anc);
        }
    }
    ExpandedPath { targets, ancestors }
}

struct NormalizedHome {
    allow_seed: PathBuf,
    extra_deny_seed: Option<PathBuf>,
}

fn normalize_home(home: &Path) -> Option<NormalizedHome> {
    if !home.is_absolute() {
        return None;
    }
    let stripped = strip_windows_verbatim(home);
    if has_traversal_segment(home) {
        let canonical = strip_windows_verbatim(&std::fs::canonicalize(home).ok()?);
        let lexical = lexical_collapse(&stripped);
        let extra_deny_seed = (lexical != canonical).then_some(lexical);
        Some(NormalizedHome {
            allow_seed: canonical,
            extra_deny_seed,
        })
    } else {
        Some(NormalizedHome {
            allow_seed: stripped.components().collect(),
            extra_deny_seed: None,
        })
    }
}

struct HomeScope {
    deny_homes: Vec<PathBuf>,
    allow_homes: Vec<PathBuf>,
    ancestors: Vec<PathBuf>,
}

fn build_home_scope(home: &Path) -> Option<HomeScope> {
    let normalized = normalize_home(home)?;
    let mut scope = HomeScope {
        deny_homes: Vec::new(),
        allow_homes: Vec::new(),
        ancestors: Vec::new(),
    };
    let allow_expanded = expand_path_ancestors(&normalized.allow_seed);
    for target in allow_expanded.targets {
        push_unique_path(&mut scope.allow_homes, target.clone());
        push_unique_path(&mut scope.deny_homes, target);
    }
    for anc in allow_expanded.ancestors {
        push_unique_path(&mut scope.ancestors, anc);
    }
    if let Some(extra_deny) = &normalized.extra_deny_seed {
        let deny_expanded = expand_path_ancestors(extra_deny);
        for target in deny_expanded.targets {
            push_unique_path(&mut scope.deny_homes, target);
        }
        for anc in deny_expanded.ancestors {
            push_unique_path(&mut scope.ancestors, anc);
        }
    }
    Some(scope)
}

fn overlaps_dot_craft_root(
    candidate: &Path,
    dot_craft: &Path,
    case_insensitive: bool,
    rule: CraftRule,
) -> bool {
    if path_starts_with(dot_craft, candidate, case_insensitive) {
        return true;
    }
    let Some(tail) = tail_after_prefix(candidate, dot_craft, case_insensitive) else {
        return false;
    };
    !is_allowed_dot_craft_tail(&tail, case_insensitive, rule)
}

fn overlaps_canonical_dir(candidate: &Path, path: &Path, case_insensitive: bool) -> bool {
    std::fs::canonicalize(path).is_ok_and(|canon| {
        paths_overlap(candidate, &strip_windows_verbatim(&canon), case_insensitive)
    })
}

fn overlaps_sources_root(
    candidate: &Path,
    sources: &Path,
    case_insensitive: bool,
    rule: CraftRule,
) -> bool {
    if let Some(rest) = tail_after_prefix(candidate, sources, case_insensitive) {
        return !is_allowed_sources_tail(&rest, rule);
    }
    path_starts_with(sources, candidate, case_insensitive)
}

fn overlaps_home_craft(
    candidate: &Path,
    home: &Path,
    case_insensitive: bool,
    rule: CraftRule,
) -> bool {
    let dot_craft = home.join(".craft");
    if overlaps_dot_craft_root(candidate, &dot_craft, case_insensitive, rule) {
        return true;
    }
    if let Ok(canon_dc) = std::fs::canonicalize(&dot_craft)
        && overlaps_dot_craft_root(
            candidate,
            &strip_windows_verbatim(&canon_dc),
            case_insensitive,
            rule,
        )
    {
        return true;
    }
    if let Ok(canon_sources) = std::fs::canonicalize(dot_craft.join("sources"))
        && overlaps_sources_root(
            candidate,
            &strip_windows_verbatim(&canon_sources),
            case_insensitive,
            rule,
        )
    {
        return true;
    }
    SENSITIVE_CRAFT_SUBDIRS
        .iter()
        .any(|sub| overlaps_canonical_dir(candidate, &dot_craft.join(sub), case_insensitive))
}

fn overlaps_home_sensitive_subdirs(candidate: &Path, home: &Path, case_insensitive: bool) -> bool {
    SENSITIVE_HOME_SUBDIRS.iter().any(|sub| {
        let sub_path = home.join(sub);
        path_starts_with(candidate, &sub_path, case_insensitive)
            || overlaps_canonical_dir(candidate, &sub_path, case_insensitive)
    })
}

fn overlaps_single_home(
    candidate: &Path,
    home: &Path,
    case_insensitive: bool,
    rule: CraftRule,
) -> bool {
    path_starts_with(home, candidate, case_insensitive)
        || overlaps_home_craft(candidate, home, case_insensitive, rule)
        || overlaps_home_sensitive_subdirs(candidate, home, case_insensitive)
}

fn overlaps_home_scope(
    candidate: &Path,
    scope: &HomeScope,
    case_insensitive: bool,
    rule: CraftRule,
) -> bool {
    if scope
        .ancestors
        .iter()
        .any(|anc| path_starts_with(anc, candidate, case_insensitive))
    {
        return true;
    }
    scope
        .deny_homes
        .iter()
        .any(|home| overlaps_single_home(candidate, home, case_insensitive, rule))
}

fn matches_root_or_canon(
    path: &Path,
    root: &Path,
    case_insensitive: bool,
    mut check: impl FnMut(&Path) -> bool,
) -> bool {
    if !root.is_absolute() {
        return check(root);
    }
    let expanded = expand_path_ancestors(root);
    expanded.targets.iter().any(|target| check(target))
        || expanded
            .ancestors
            .iter()
            .any(|anc| path_starts_with(anc, path, case_insensitive))
}

fn is_sensitive_home_container_tail(tail: &[Component<'_>], case_insensitive: bool) -> bool {
    match tail {
        [] | [Component::Normal(_)] => true,
        [Component::Normal(_user), Component::Normal(subdir), ..] => SENSITIVE_HOME_SUBDIRS
            .iter()
            .any(|s| eq_path_segment(subdir, s, case_insensitive)),
        _ => false,
    }
}

fn is_sensitive_home_container_path(path: &Path, container: &Path, case_insensitive: bool) -> bool {
    if path_starts_with(container, path, case_insensitive) {
        return true;
    }
    tail_after_prefix(path, container, case_insensitive)
        .is_some_and(|tail| is_sensitive_home_container_tail(&tail, case_insensitive))
}

fn path_is_under_home_within(
    path: &Path,
    home_scope: Option<&HomeScope>,
    root: &Path,
    case_insensitive: bool,
) -> bool {
    home_scope.is_some_and(|scope| {
        scope.allow_homes.iter().any(|home| {
            path_starts_with(home, root, case_insensitive)
                && path_starts_with(path, home, case_insensitive)
        })
    })
}

fn is_sensitive_system_dir_with_roots<P: AsRef<Path>>(
    path: &Path,
    home_scope: Option<&HomeScope>,
    case_insensitive: bool,
    system_roots: &[P],
    home_containers: &[P],
    root_homes: &[P],
) -> bool {
    if system_roots.iter().any(|root| {
        matches_root_or_canon(path, root.as_ref(), case_insensitive, |r| {
            paths_overlap(path, r, case_insensitive)
        })
    }) {
        return true;
    }
    if home_containers.iter().any(|container| {
        matches_root_or_canon(path, container.as_ref(), case_insensitive, |c| {
            is_sensitive_home_container_path(path, c, case_insensitive)
        })
    }) {
        return true;
    }
    if root_homes.iter().any(|root| {
        matches_root_or_canon(path, root.as_ref(), case_insensitive, |r| {
            !path_is_under_home_within(path, home_scope, r, case_insensitive)
                && paths_overlap(path, r, case_insensitive)
        })
    }) {
        return true;
    }
    is_sensitive_windows_dir(path)
}

fn is_sensitive_system_dir(
    path: &Path,
    home_scope: Option<&HomeScope>,
    case_insensitive: bool,
) -> bool {
    is_sensitive_system_dir_with_roots(
        path,
        home_scope,
        case_insensitive,
        SENSITIVE_SYSTEM_ROOTS,
        SENSITIVE_HOME_CONTAINERS,
        SENSITIVE_ROOT_HOMES,
    )
}

#[cfg(all(test, unix))]
pub(super) fn is_sensitive_system_dir_with_custom_roots(
    path: &Path,
    home: Option<&Path>,
    case_insensitive: bool,
    system_roots: &[&Path],
    home_containers: &[&Path],
    root_homes: &[&Path],
) -> bool {
    let scope = home.and_then(build_home_scope);
    is_sensitive_system_dir_with_roots(
        path,
        scope.as_ref(),
        case_insensitive,
        system_roots,
        home_containers,
        root_homes,
    )
}

struct SourcesScope {
    roots: Vec<PathBuf>,
    ancestors: Vec<PathBuf>,
}

fn sources_root_scope(raw_sources: &Path) -> Option<SourcesScope> {
    if raw_sources.as_os_str().is_empty() {
        return Some(SourcesScope {
            roots: Vec::new(),
            ancestors: Vec::new(),
        });
    }
    if !raw_sources.is_absolute() {
        return None;
    }
    let stripped = strip_windows_verbatim(raw_sources);
    let seeds: Vec<PathBuf> = if has_traversal_segment(raw_sources) {
        let canonical = strip_windows_verbatim(&std::fs::canonicalize(raw_sources).ok()?);
        let lexical = lexical_collapse(&stripped);
        if lexical == canonical {
            vec![canonical]
        } else {
            vec![lexical, canonical]
        }
    } else {
        vec![stripped.components().collect()]
    };
    let mut scope = SourcesScope {
        roots: Vec::new(),
        ancestors: Vec::new(),
    };
    for seed in &seeds {
        let expanded = expand_path_ancestors(seed);
        for target in expanded.targets {
            push_unique_path(&mut scope.roots, target);
        }
        for anc in expanded.ancestors {
            push_unique_path(&mut scope.ancestors, anc);
        }
    }
    Some(scope)
}

fn overlaps_sources_scope(candidate: &Path, scope: &SourcesScope, case_insensitive: bool) -> bool {
    if scope
        .ancestors
        .iter()
        .any(|anc| path_starts_with(anc, candidate, case_insensitive))
    {
        return true;
    }
    scope
        .roots
        .iter()
        .any(|root| overlaps_sources_root(candidate, root, case_insensitive, CraftRule::ReadDir))
}

fn sources_roots_tail_mismatch(
    norm: &Path,
    canon: &Path,
    roots: &[PathBuf],
    case_insensitive: bool,
) -> bool {
    let Some(norm_tail) = roots
        .iter()
        .find_map(|root| tail_after_prefix(norm, root, case_insensitive))
    else {
        return false;
    };
    let Some(canon_tail) = roots
        .iter()
        .find_map(|root| tail_after_prefix(canon, root, case_insensitive))
    else {
        return true;
    };
    !components_slice_equal(&norm_tail, &canon_tail, case_insensitive)
}

fn dot_craft_sources_tail(path: &Path, case_insensitive: bool) -> Option<Vec<Component<'_>>> {
    let comps: Vec<Component<'_>> = path.components().collect();
    for (i, comp) in comps.iter().enumerate() {
        if let Component::Normal(seg) = comp
            && eq_path_segment(seg, ".craft", case_insensitive)
            && let Some(Component::Normal(next)) = comps.get(i + 1)
            && eq_path_segment(next, "sources", case_insensitive)
        {
            return Some(comps.get(i + 2..).unwrap_or(&[]).to_vec());
        }
    }
    None
}

fn dot_craft_sources_tail_mismatch(norm: &Path, canon: &Path, case_insensitive: bool) -> bool {
    let Some(norm_tail) = dot_craft_sources_tail(norm, case_insensitive) else {
        return false;
    };
    let Some(canon_tail) = dot_craft_sources_tail(canon, case_insensitive) else {
        return false;
    };
    !components_slice_equal(&norm_tail, &canon_tail, case_insensitive)
}

fn home_sources_roots(scope: &HomeScope) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for home in &scope.deny_homes {
        let dot_craft = home.join(".craft");
        let sources = dot_craft.join("sources");
        push_unique_path(&mut roots, sources.clone());
        if let Ok(canon_dc) = std::fs::canonicalize(&dot_craft) {
            push_unique_path(
                &mut roots,
                strip_windows_verbatim(&canon_dc).join("sources"),
            );
        }
        if let Ok(canon_sources) = std::fs::canonicalize(&sources) {
            push_unique_path(&mut roots, strip_windows_verbatim(&canon_sources));
        }
    }
    roots
}

fn overlaps_custom_sources_root(
    norm: &Path,
    canon: &Path,
    sources_root: &Path,
    case_insensitive: bool,
) -> bool {
    let Some(scope) = sources_root_scope(sources_root) else {
        return true;
    };
    overlaps_sources_scope(norm, &scope, case_insensitive)
        || overlaps_sources_scope(canon, &scope, case_insensitive)
        || sources_roots_tail_mismatch(norm, canon, &scope.roots, case_insensitive)
}

fn is_sensitive_path(
    norm: &Path,
    canon: &Path,
    home: Option<&Path>,
    case_insensitive: bool,
    rule: CraftRule,
) -> bool {
    if norm.parent().is_none() || canon.parent().is_none() {
        return true;
    }
    let scope = match home {
        Some(h) => match build_home_scope(h) {
            Some(s) => Some(s),
            None => return true,
        },
        None => None,
    };
    if is_sensitive_system_dir(norm, scope.as_ref(), case_insensitive)
        || is_sensitive_system_dir(canon, scope.as_ref(), case_insensitive)
    {
        return true;
    }
    if is_sensitive_dot_craft_path(norm, case_insensitive, rule)
        || is_sensitive_dot_craft_path(canon, case_insensitive, rule)
    {
        return true;
    }
    if matches!(rule, CraftRule::ReadDir)
        && dot_craft_sources_tail_mismatch(norm, canon, case_insensitive)
    {
        return true;
    }
    scope.as_ref().is_some_and(|s| {
        overlaps_home_scope(norm, s, case_insensitive, rule)
            || overlaps_home_scope(canon, s, case_insensitive, rule)
            || (matches!(rule, CraftRule::ReadDir)
                && sources_roots_tail_mismatch(
                    norm,
                    canon,
                    &home_sources_roots(s),
                    case_insensitive,
                ))
    })
}

pub(super) fn is_sensitive_dir_with_case_and_sources(
    norm: &Path,
    canon: &Path,
    home: Option<&Path>,
    sources_root: Option<&Path>,
    case_insensitive: bool,
) -> bool {
    is_sensitive_path(norm, canon, home, case_insensitive, CraftRule::ReadDir)
        || sources_root
            .is_some_and(|root| overlaps_custom_sources_root(norm, canon, root, case_insensitive))
}

#[cfg(test)]
pub(super) fn is_sensitive_dir_with_case(
    norm: &Path,
    canon: &Path,
    home: Option<&Path>,
    case_insensitive: bool,
) -> bool {
    is_sensitive_path(norm, canon, home, case_insensitive, CraftRule::ReadDir)
}

pub(super) fn is_sensitive_cache_root_with_case(
    norm: &Path,
    canon: &Path,
    home: Option<&Path>,
    case_insensitive: bool,
) -> bool {
    is_sensitive_path(norm, canon, home, case_insensitive, CraftRule::CacheRoot)
}

/// True when `norm` or `canon` is a sensitive directory for an `--add-dir` grant.
///
/// Rejects filesystem roots, sensitive system roots (and their canonical targets and canonicalized
/// proper ancestors: `/etc`, `/private/etc`, `/proc`, `/sys`, `/dev`, `/run`, `/private/var/run`,
/// `/var/log`, `/private/var/log`, `/boot`, `/System`, `/Library`, `/private/var/db`, `/root`,
/// `/private/var/root` unless the candidate is under a resolved `$HOME` within them, Windows
/// `<drive>:\Windows`, `<drive>:\ProgramData`, and UNC admin-share equivalents such as
/// `\\<host>\<share>\Windows`, `\\<host>\<share>\ProgramData`, and `\\<host>\<share>\Users`),
/// user-home container roots, depth-1 user home roots, and any user's sensitive subdirs beneath
/// them (`/home`, `/Users`, `/var/home`, `<drive>:\Users`, `<container>/<user>`, and
/// `<container>/<user>/{.ssh,.aws,.gnupg,.kube,.config}`), `$HOME` and all its lexical/canonical
/// ancestors (even when `$HOME` does not yet exist beneath a symlinked parent),
/// `$HOME/.ssh`/`.aws`/`.gnupg`/`.kube`/`.config`, intermediate symlinks that change the relative
/// path beneath `.craft/sources`, and every path under `.craft` (including symlinked `.craft` and
/// `.craft/sources`) except prepared repositories matching
/// `.craft/sources/<host>/.../<name>.<12-hex>@<rev>`. Fails closed (`true`) when `home` is `Some`
/// and relative or contains unresolvable `.`/`..` segments.
#[must_use]
pub fn is_sensitive_dir(norm: &Path, canon: &Path, home: Option<&Path>) -> bool {
    is_sensitive_path(
        norm,
        canon,
        home,
        CASE_INSENSITIVE_PATHS,
        CraftRule::ReadDir,
    )
}

/// True when `norm` or `canon` is too sensitive to serve as a sources cache root
/// (`CRAFT_SOURCES_DIR` or `~/.craft/sources`).
///
/// Enforces the same protections as [`is_sensitive_dir`], while permitting `.craft/sources` itself
/// (and subdirectories under it) as the cache root.
#[must_use]
pub fn is_sensitive_cache_root(norm: &Path, canon: &Path, home: Option<&Path>) -> bool {
    is_sensitive_cache_root_with_case(norm, canon, home, CASE_INSENSITIVE_PATHS)
}

#[cfg(unix)]
pub(super) fn passwd_home() -> Option<PathBuf> {
    let user = nix::unistd::User::from_uid(nix::unistd::getuid()).ok()??;
    Some(user.dir).filter(|d| !d.as_os_str().is_empty())
}

#[cfg(not(unix))]
pub(super) fn passwd_home() -> Option<PathBuf> {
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

pub(super) fn ambient_home() -> Option<PathBuf> {
    ambient_home_from(
        std::env::var_os("HOME"),
        std::env::var_os("USERPROFILE"),
        cfg!(windows),
        passwd_home,
    )
}

pub(super) fn ambient_sources_dir_from(raw: Option<OsString>) -> Option<PathBuf> {
    raw.filter(|s| !s.is_empty()).map(PathBuf::from)
}

pub(super) fn ambient_sources_dir() -> Option<PathBuf> {
    ambient_sources_dir_from(std::env::var_os("CRAFT_SOURCES_DIR"))
}
