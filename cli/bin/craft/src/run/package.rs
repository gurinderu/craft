//! OpenCode's own copy of craft's package of this release, found where OpenCode 2.x caches a git
//! plugin (observed on 2.4.3: `<cache>/opencode/npm/git-craft-<hash>/<timestamp>/node_modules/
//! craft-opencode`, the Claude Code manifest under its `integrations/claude-code`): the root a
//! shell-launched OpenCode run takes, where craft's own agents may read the skills (realm
//! @nick/craft, node #953). Never from an agent's rules, which the reviewed repository's own
//! `.opencode/` config can write: only a copy this user owns, links resolved, that no other user can
//! write, is taken.

use std::path::{Path, PathBuf};

/// The plugin root of the newest copy of craft's package of `version` in OpenCode's cache
/// (`$XDG_CACHE_HOME/opencode`, else `$HOME/.cache/opencode`) that [`trusted`] holds.
pub(crate) fn cached(
    cache: Option<PathBuf>,
    home: Option<PathBuf>,
    version: &str,
) -> Option<PathBuf> {
    let base = cache.or_else(|| home.map(|h| h.join(".cache")))?;
    let mut copies = copies(&base.join("opencode").join("npm"));
    copies.sort_by_key(|c| std::cmp::Reverse(c.0));
    copies.into_iter().find_map(|(_, package)| {
        trusted(&package).filter(|root| version_of(root).as_deref() == Some(version))
    })
}

/// Each `git-craft-*/<timestamp>/node_modules/craft-opencode` under `npm`, by its timestamp.
fn copies(npm: &Path) -> Vec<(u128, PathBuf)> {
    let dirs = |p: &Path| -> Vec<PathBuf> {
        std::fs::read_dir(p)
            .map(|d| d.filter_map(Result::ok).map(|e| e.path()).collect())
            .unwrap_or_default()
    };
    dirs(npm)
        .into_iter()
        .filter(|d| {
            d.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("git-craft-"))
        })
        .flat_map(|d| dirs(&d))
        .filter_map(|t| {
            let stamp = t.file_name()?.to_str()?.parse().ok()?;
            Some((stamp, t.join("node_modules").join("craft-opencode")))
        })
        .collect()
}

/// The version a plugin root's manifest names.
fn version_of(root: &Path) -> Option<String> {
    let text = std::fs::read_to_string(root.join(".claude-plugin/plugin.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_str(&text).ok()?;
    manifest.get("version")?.as_str().map(str::to_owned)
}

/// The parts of the package a run reads, under its directory.
const PARTS: [&str; 4] = [
    "skills",
    "integrations/claude-code",
    "integrations/claude-code/.claude-plugin",
    "integrations/claude-code/.claude-plugin/plugin.json",
];

/// The plugin root of `package` when this user may trust it: the package and each part a run
/// reads, links resolved, lie within it, owned by this user and writable by no other; each skill's
/// directory too; and every directory above it owned by this user or root and writable by no
/// other, a root-owned sticky one (`/tmp`) aside.
#[cfg(unix)]
fn trusted(package: &Path) -> Option<PathBuf> {
    trusted_by(package, nix::unistd::geteuid().as_raw())
}

/// [`trusted`] for the user `uid`.
#[cfg(unix)]
fn trusted_by(package: &Path, uid: u32) -> Option<PathBuf> {
    use std::os::unix::fs::MetadataExt;
    let meta = |p: &Path| std::fs::metadata(p).map(|m| (m.uid(), m.mode()));
    let own = |p: &Path| meta(p).is_ok_and(|(owner, mode)| mine(owner, mode, uid));
    let real = package.canonicalize().ok()?;
    let above = real
        .ancestors()
        .skip(1)
        .all(|a| meta(a).is_ok_and(|(owner, mode)| safe_above(owner, mode, uid)));
    let parts = PARTS.iter().all(|rel| {
        real.join(rel)
            .canonicalize()
            .is_ok_and(|p| p.starts_with(&real) && own(&p))
    });
    let skills = std::fs::read_dir(real.join("skills")).ok()?.all(|e| {
        e.ok()
            .and_then(|e| e.path().canonicalize().ok())
            .is_some_and(|p| p.starts_with(&real) && own(&p))
    });
    (above && own(&real) && parts && skills).then(|| real.join("integrations/claude-code"))
}

/// Whether a part of the package with `owner` and `mode` is the user `uid`'s alone: owned by them
/// and writable by no other.
#[cfg(unix)]
fn mine(owner: u32, mode: u32, uid: u32) -> bool {
    owner == uid && mode & 0o022 == 0
}

/// Whether a directory above the package with `owner` and `mode` keeps others from replacing it:
/// owned by the user `uid` or root and writable by no other, or root's and sticky.
#[cfg(unix)]
fn safe_above(owner: u32, mode: u32, uid: u32) -> bool {
    (owner == uid || owner == 0) && (mode & 0o022 == 0 || (owner == 0 && mode & 0o1000 != 0))
}

/// No owner to check off Unix: no copy is taken.
#[cfg(not(unix))]
fn trusted(_package: &Path) -> Option<PathBuf> {
    None
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
