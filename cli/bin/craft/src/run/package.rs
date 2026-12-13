//! OpenCode's own copy of craft's package of this release, found where OpenCode 2.x caches a git
//! plugin (observed on 2.4.3: `<cache>/opencode/npm/git-craft-<hash>/<generation>/node_modules/
//! craft-opencode`, the generation's `package.json` naming the source it was fetched from): the
//! root a shell-launched OpenCode run takes, where craft's own agents may read the skills (realm
//! @nick/craft, node #953). Never from an agent's rules, which the reviewed repository's own
//! `.opencode/` config can write: only a copy fetched from craft's own repository at this release's
//! tag, one of the two newest generations OpenCode has not rejected, reached from `npm` through no
//! symbolic link, that this user alone may write ([`trust`]), is taken.

use std::path::{Path, PathBuf};

#[path = "package_trust.rs"]
mod trust;

/// The source a generation of craft's package of `version` names in its `package.json`, as
/// `opencode plugin add git+https://github.com/gurinderu/craft#opencode-v<version>` writes it.
fn source(version: &str) -> String {
    format!("github:gurinderu/craft#opencode-v{version}")
}

/// The plugin root of the newest copy of craft's package of `version` in OpenCode's cache
/// (`$XDG_CACHE_HOME/opencode`, else `$HOME/.cache/opencode`) that this user may trust; each copy
/// refused is said in `log` with why.
pub(crate) fn cached(
    cache: Option<PathBuf>,
    home: Option<PathBuf>,
    version: &str,
    log: &dyn Fn(&str),
) -> Option<PathBuf> {
    let base = cache.or_else(|| home.map(|h| h.join(".cache")))?;
    let npm = base.join("opencode").join("npm");
    let mut copies = copies(&npm);
    copies.sort_by_key(|c| std::cmp::Reverse(c.0));
    copies.into_iter().find_map(|(_, generation)| {
        taken(&npm, &generation, version)
            .map_err(|why| {
                let Some(why) = why else { return };
                log(&format!(
                    "⚠️ OpenCode's cached craft package in {} is not taken as the plugin root: {why}",
                    craft_review::plain::visible(&generation.display().to_string())
                ));
            })
            .ok()
    })
}

/// The plugin root of the copy in `generation` under `npm` when it is craft's package of `version`,
/// fetched from craft's repository, reached through no link and trusted; else why not. A copy of
/// another version is passed over unsaid: OpenCode keeps older ones.
fn taken(npm: &Path, generation: &Path, version: &str) -> Result<PathBuf, Option<String>> {
    let named = trust::manifest(&generation.join("package.json")).and_then(|p| {
        p.get("dependencies")?
            .get("craft-opencode")?
            .as_str()
            .map(str::to_owned)
    });
    let package = generation.join("node_modules").join("craft-opencode");
    let root = package.join("integrations/claude-code");
    let found = trust::manifest(&root.join(".claude-plugin/plugin.json"))
        .and_then(|m| m.get("version")?.as_str().map(str::to_owned));
    if found.as_deref() != Some(version) {
        return Err(None);
    }
    if named != Some(source(version)) {
        return Err(Some(format!("its source is not {}", source(version))));
    }
    if let Some(link) = linked(npm, &package) {
        return Err(Some(format!(
            "{} on its way is a symbolic link",
            link.display()
        )));
    }
    trust::trusted(generation, &package).map_err(Some)
}

/// The first directory from `npm` down to `package` that is a symbolic link: a link there would
/// let the copy's real place escape the checks of the directories above it.
fn linked(npm: &Path, package: &Path) -> Option<PathBuf> {
    let below = package.strip_prefix(npm).ok()?;
    let mut at = npm.to_path_buf();
    std::iter::once(None)
        .chain(below.components().map(Some))
        .find_map(|c| {
            if let Some(c) = c {
                at.push(c);
            }
            std::fs::symlink_metadata(&at)
                .is_ok_and(|m| m.file_type().is_symlink())
                .then(|| at.clone())
        })
}

/// Each generation under `npm` of a `git-craft-*` plugin, by its number: the two newest of each
/// that OpenCode has not marked rejected (`<generation>.rejected` beside it), which are all it
/// keeps from its collection.
fn copies(npm: &Path) -> Vec<(u128, PathBuf)> {
    let names = |p: &Path| -> Vec<String> {
        std::fs::read_dir(p)
            .map(|d| {
                d.filter_map(Result::ok)
                    .filter_map(|e| e.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default()
    };
    names(npm)
        .into_iter()
        .filter(|n| n.starts_with("git-craft-"))
        .flat_map(|plugin| {
            let dir = npm.join(plugin);
            let all = names(&dir);
            let mut kept: Vec<u128> = all
                .iter()
                .filter(|n| !all.contains(&format!("{n}.rejected")))
                .filter_map(|n| n.parse().ok())
                .collect();
            kept.sort_unstable_by(|a, b| b.cmp(a));
            kept.truncate(2);
            kept.into_iter().map(move |g| (g, dir.join(g.to_string())))
        })
        .collect()
}

#[cfg(test)]
#[path = "package_tests.rs"]
mod tests;
