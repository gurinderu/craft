//! The two plugins Codex's delivery splits into, `--lay <dir> --plugin review|developer`, by the marks of
//! `skills/deliveries.json` (realm @nick/craft, node #924). Codex installs the repository root as it stands today, so
//! there is no whole delivery to lay; and it leaves every symlink out of the plugin root it copies, so each tree holds
//! real files only. `--branch <name> --message <text> --plugin both` commits the two as one commit, tagged
//! `codex-v<version>`, as a release does once it names `craft-review` (.github/workflows/codex-plugin.yml): none has yet.

use std::path::{Path, PathBuf};

use super::inputs::names;
use super::opencode::{files_under, module_closure, scripts_named};
use super::split::{self, Lay, Manifest, carried, carry};
use crate::plugins::REVIEW;
use crate::skills::{CODEX_MANIFEST, SKILLS};

const PLUGIN: Manifest = Manifest {
    source: CODEX_MANIFEST,
    at: CODEX_MANIFEST,
    shared: &["version", "author", "license"],
    names_skills: true,
};
/// Codex's body of the entry skill, the one its review plugin carries (realm @nick/craft, node #854).
const ENTRY_BODY: &str = "skills/craft/codex.md";
const SHARED: &str = "integrations/shared";
/// What the review tree holds beside its skills and the scripts of [`SHARED`], each at the checkout's own path, so
/// the manifest, the hooks and the binary find in it what they find in a checkout. The binary takes a directory for
/// craft's root by the Claude Code manifest in it (`plugin_root_at`) and puts those agents' prompts before a task; its
/// own prompts are compiled in, and `content/` is here for the skills, which send a session to files of these two. The
/// README and the license are the ones an install of the repository root has.
const HELD: [&str; 9] = [
    CODEX_MANIFEST,
    "README.md",
    "LICENSE",
    "bin/craft",
    "content/profiles",
    "content/prompts",
    crate::skills::MANIFEST,
    crate::skills::AGENTS,
    "integrations/claude-code/hooks/hooks.json",
];

/// The layout `argv`'s `--plugin` names, if any, and `argv` without that option.
pub fn asked(argv: &[String]) -> Result<(Option<Lay>, Vec<String>), String> {
    split::asked(
        argv,
        &[("review", lay_review), ("developer", lay_developer)],
        &[("both", |root, into| {
            split::lay_both(root, into, [lay_review, lay_developer])
        })],
    )
}

/// The tag of a commit of the two plugins, all this host commits: the version their manifests carry.
pub fn tag(root: &Path, _: bool) -> Result<String, String> {
    let version = split::version_in(root, CODEX_MANIFEST)?;
    let version = split::one_version(root, CODEX_MANIFEST, version)?;
    Ok(format!("codex-v{version}"))
}

/// The review plugin's tree: the skills it carries, the entry skill holding Codex's body alone, [`HELD`], and of
/// [`SHARED`] every shell script (the binary's wrapper and the hooks) and each module a carried skill has a session run.
pub fn lay_review(root: &Path, into: &Path) -> Result<PathBuf, String> {
    let skills = carried(root, REVIEW)?;
    super::output::lay(root, into, REVIEW, |copy| {
        for skill in &skills {
            carry(root, copy, &format!("{SKILLS}/{skill}"))?;
        }
        split::lay_entry(root, copy, ENTRY_BODY)?;
        for held in HELD {
            carry(root, copy, held)?;
        }
        for script in scripts(root, copy)? {
            carry(root, copy, &script)?;
        }
        Ok(())
    })
}

/// The developer plugin's tree ([`split::lay_developer`]).
pub fn lay_developer(root: &Path, into: &Path) -> Result<PathBuf, String> {
    split::lay_developer(root, into, &PLUGIN)
}

/// The files of [`SHARED`] the review tree needs, relative to `root`: its shell scripts, and the modules that the
/// Markdown of the skills laid in `copy` names, with what those import.
fn scripts(root: &Path, copy: &Path) -> Result<Vec<String>, String> {
    let mut texts = Vec::new();
    files_under(copy, SKILLS, &mut texts)?;
    let mut all = module_closure(root, &scripts_named(copy, &texts)?)?;
    let shell = names(&root.join(SHARED))?.into_iter();
    all.extend(
        shell
            .filter(|n| n.ends_with(".sh"))
            .map(|n| format!("{SHARED}/{n}")),
    );
    Ok(all)
}

#[cfg(test)]
pub(super) mod tests;
