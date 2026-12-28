//! The prompts of a review: the scout, every lens, the dedup pass and the verifiers, each rendered
//! from `content/prompts/` with the values `integrations/shared/review-lens-prompts.mjs`, `integrations/shared/review-dedup.mjs`
//! and `integrations/shared/review-verify.mjs` compute for the same template — what is chosen or joined is chosen
//! here and passed in.

use craft_step::claude::plugin;
use craft_store::js::JsStr;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::sources::Sources;

mod adjudicate;
mod briefing;
#[cfg(test)]
mod consumers_tests;
mod critic;
#[cfg(test)]
mod delta_tests;
#[cfg(test)]
mod design_tests;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod floor_tests;
mod lens;
#[cfg(test)]
mod memory_tests;
mod merged;
#[cfg(test)]
mod parity;
#[cfg(test)]
mod prefix_tests;
mod prose;
mod red_team;
#[cfg(test)]
mod refine_tests;
#[cfg(test)]
mod runbook_tests;
mod scout;
mod seam;
pub mod skills;
mod touched;
mod units;
#[cfg(test)]
mod units_parity;
mod verify;
pub use adjudicate::{adjudicate_prompt, carry_prompt, sanitize};
pub use briefing::briefing;
pub use critic::{CriticIn, critic_prior, critic_prompt, extra_lens_prompt};
pub use lens::{LensIn, catalogue_line, lens_prompt, prior_found_summary, rule_id, rules};
pub use merged::{merged_lens_prompt, merged_memory_shown};
pub use red_team::red_team_prompt;
pub use scout::{dedup_prompt, scout_prompt};
pub use seam::{contract_prompt, seam_prompt};
pub use touched::touched_prompt;
pub use units::slice_lens_prompt;
pub use verify::{batch_verify_prompt, verify_prompt};

/// The skill directory an audit (`installed_only`) reads from its installation on disk.
const REVIEW_RULES_DIR: &str = "skills/review-rules";
/// The file that marks a root as the review's.
const REVIEW_RULES: &str = "skills/review-rules/SKILL.md";
/// How much of a model-authored field enters a prompt, as `flattenField` caps it.
const FIELD_MAX: usize = 500;
/// How much of the commit log stands in for the stated spec.
pub(crate) const SPEC_MAX: usize = 4000;

/// What every prompt of one run is rendered from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PromptContext {
    pub repo: String,
    /// The repository's top, which the change's paths are read from, when the run started below it
    /// (`--cwd` a subdirectory); empty when it is `repo`. Optional, so a state written before it
    /// reads as a run started at the top.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub top: String,
    pub base: String,
    /// The commit messages of the change, capped: the lenses' STATED SPEC block.
    pub spec: String,
    pub craft_root: Option<String>,
    pub craft_version: Option<String>,
    /// Audit tasks take their criteria only from this installation (realm @nick/craft, #714).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub installed_only: bool,
    /// Which round of a branch's review the lenses are told this is: a first review, or a re-review
    /// of the fix commits or of the whole diff again. Optional, so a state written before it reads
    /// as a first review.
    #[serde(default, skip_serializing_if = "ReScope::is_first")]
    pub re_review: ReScope,
    /// Strict mode: the maintainability bar is a presumption of block (`strict` in
    /// `integrations/shared/review-run-args.mjs`). Optional, so a state written before it reads as a default review.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub strict: bool,
    /// The binary runs the change's mutants beside the lens rounds ([`crate::gate::mutants`]): the
    /// tests lens is told so. Optional, so a state written before it reads as a run without them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mutants: bool,
    /// The lens composition the reviewer's profile gives this run ([`crate::composition`]).
    /// Optional, so a state written before it reads as a run with none.
    #[serde(
        default,
        skip_serializing_if = "crate::composition::Composition::is_empty"
    )]
    pub composition: crate::composition::Composition,
    /// The reviewer's allowed lenses ([`crate::composition::allow`], realm @nick/craft, node
    /// #844): kept so a resumed run applies the list it started with. Optional, so a state written
    /// before it reads as a run with none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allowed: Option<crate::composition::allow::Allowed>,
    /// The project's properties the reviewer's profile sets (realm @nick/craft, node #654), which
    /// each plan reads beside its scout's answer. Optional, so a state written before it reads as a
    /// run with none.
    #[serde(
        default,
        skip_serializing_if = "crate::project::properties::Properties::is_empty"
    )]
    pub project: crate::project::properties::Properties,
    /// The integration points' sources the run prepared, for the lenses and verifiers that read
    /// them. Optional, so a state written before it reads as a run with none.
    #[serde(default, skip_serializing_if = "Sources::is_empty")]
    pub sources: Sources,
    /// The consumers list the run prepared (realm @nick/craft, node #529), for every judging
    /// lens. Optional, so a state written before it reads as a run with none.
    #[serde(default, skip_serializing_if = "crate::consumers::Consumers::is_empty")]
    pub consumers: crate::consumers::Consumers,
    /// The design lens's seed the run prepared ([`crate::design`]): what the change adds, and a
    /// Rust change's crate delta. Optional, so a state written before it reads as a run with none.
    #[serde(default, skip_serializing_if = "crate::design::Seed::is_empty")]
    pub design: crate::design::Seed,
    /// How a delta was read across a merge ([`crate::git::across`]): its synthetic base, which the
    /// lenses diff from, and its seam files. None on every other run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub across: Option<crate::git::across::Across>,
    /// The code graph's project of the repository, craft's own, which the consumers list indexes
    /// and the metrics lenses and their verifier name (realm @nick/craft, node #529); empty when it
    /// could not be named, and then the metrics lenses do not run, the report saying why. Optional, so a state written before it reads
    /// as a run with none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub graph_project: String,
    /// The directory of the change the run reviews (`path`, [`crate::scope`]): the scout is told
    /// it, and the lenses read only its files. Optional, so a state written before it reads as a
    /// review of the whole change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// The memory's records the lenses are handed, read once after the recall (realm
    /// @nick/craft, node #874). Optional, so a state written before it reads as a run with none.
    #[serde(default, skip_serializing_if = "crate::memory::Slot::is_empty")]
    pub memory: crate::memory::Slot,
    /// The changed prose the general profile took ([`crate::coverage::is_prose`]), which a lens
    /// reading it is told to check as claims about the code (realm @nick/craft, node #934).
    /// Optional, so a state written before it reads as a run with none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prose: Vec<String>,
}

impl PromptContext {
    /// The repository's top: [`Self::top`] when the run started below it, else `repo`.
    #[must_use]
    pub fn top(&self) -> &str {
        if self.top.is_empty() {
            &self.repo
        } else {
            &self.top
        }
    }

    /// The pathspec of `profile`'s part `files` of the change a lens reads: under a scope its
    /// files themselves, since the profile's globs would reach every file of the change; else the
    /// profile's own ([`Profile::pathspec`](crate::profile::Profile::pathspec)).
    #[must_use]
    pub fn pathspec(&self, profile: &crate::profile::Profile, files: &[String]) -> String {
        if self.scope.is_some() {
            crate::profile::literal_pathspec(files)
        } else {
            profile.pathspec(files)
        }
    }
}

/// What a round's lenses review, as `reReviewBlock` in `integrations/shared/review-lens-prompts.mjs` frames it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ReScope {
    /// A first review: no prior round, no framing.
    #[default]
    First,
    /// The fix commits since the prior round's head, which `base` then names.
    Fixes,
    /// The whole diff again on a re-review: a periodic or a forced full re-scan.
    Rescan,
}

impl ReScope {
    #[must_use]
    pub fn is_first(&self) -> bool {
        *self == Self::First
    }

    /// Whether a round with this scope and `--delta` flag `delta` reviews only fix commits rather
    /// than the whole branch.
    #[must_use]
    pub const fn is_delta(self, delta: bool) -> bool {
        matches!(self, Self::Fixes) || (delta && matches!(self, Self::First))
    }
}

/// `s` single-quoted for a shell, as `shq` in `integrations/shared/plugin-script.mjs`.
fn shq(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// A model-authored field as one prompt line: newlines flattened, spoofed rubric fences defanged,
/// trimmed, capped.
pub(crate) fn flatten(v: Option<&Value>) -> String {
    let s = crate::js::text(v);
    let one: String = s
        .split(['\r', '\n'])
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    let safe = crate::rubric_inline::defang_fences(one.js_trim());
    safe.chars().take(FIELD_MAX).collect()
}

/// The places a file inside craft may live, in the order an agent tries them, each in backticks.
fn plugin_candidates(ctx: &PromptContext, file: &str) -> String {
    let mut c = Vec::new();
    if let Some(root) = ctx.craft_root.as_deref().filter(|r| !r.is_empty()) {
        c.push(plugin_path(Path::new(root), file).display().to_string());
    }
    if !ctx.installed_only {
        c.push(format!("${{CLAUDE_PLUGIN_ROOT}}/{file}"));
        if let Some(v) = ctx.craft_version.as_deref() {
            c.extend(
                plugin::installed(v)
                    .map(|copy| format!("${{CLAUDE_CONFIG_DIR:-$HOME/.claude}}/{copy}/{file}")),
            );
        }
    }
    c.iter()
        .map(|p| format!("`{p}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Every prompt starts here: the agents run where the host session runs, not in the repository.
pub(crate) fn repo_directive(repo: &str) -> String {
    work_directive(repo, "review")
}

/// The directive pointing an agent of `work` (the review, the triage) at the repository `repo`,
/// as the retired JavaScript review engine worded it.
#[must_use]
pub fn work_directive(repo: &str, work: &str) -> String {
    format!(
        "WORKING DIRECTORY: this {work} targets the repository at {} — NOT the directory you start \
         in. Before ANY git / cargo / nix / file command, `cd` there (or pass `git -C`). Every file \
         path in this {work} is relative to that root. If that directory does not exist or is not a \
         git repository, say so and stop rather than reviewing whatever repo you happen to be \
         sitting in.\n\n",
        shq(repo)
    )
}

/// The Claude Code plugin root `dir` is or holds: `dir` itself when its manifest is there (an installed
/// copy, or the delivery directory), else the checkout's delivery `integrations/claude-code`.
#[must_use]
pub fn plugin_root_at(dir: &Path) -> Option<PathBuf> {
    [dir.to_path_buf(), dir.join(DELIVERY)]
        .into_iter()
        .find(|d| d.join(".claude-plugin/plugin.json").is_file())
}

/// Whether the plugin `root` holds the review's skills, told by the rules every review delivery
/// carries: a root without them — an empty plugin, or `craft-developer`'s, whose skills are none of
/// the review's (realm @nick/craft, node #924) — is no installation, as good as none.
#[must_use]
pub fn holds_skills(root: &Path) -> bool {
    review_rules(root).is_some()
}

/// The file that marks `root` as the review's, when it is there.
fn review_rules(root: &Path) -> Option<PathBuf> {
    Some(plugin_path(root, REVIEW_RULES)).filter(|rules| rules.is_file())
}

/// The directory the plugin `root`'s skills are read from: the one its review rules are in, so what
/// takes a root ([`holds_skills`]) and what reads it never name two — a clone made without symlinks
/// has the delivery's `skills` link as a text file beside the checkout's real directory. A root
/// without the rules: where `skills` is, as [`plugin_path`] finds it.
#[must_use]
pub fn skills_dir(root: &Path) -> PathBuf {
    review_rules(root)
        .and_then(|rules| rules.ancestors().nth(2).map(Path::to_path_buf))
        .unwrap_or_else(|| plugin_path(root, "skills"))
}

/// Where `rel` (`skills/…`, `agents`, `integrations/shared/…`) really is for the plugin `root`: under `root` itself when
/// the requested path is there, else in the other half of a checkout's layout — the repository root's
/// own `skills/`, `integrations/shared/`, `content/` beside the delivery `integrations/claude-code/agents/`. A copy
/// that dropped the delivery's symlinks (Codex installs the repository root without them) has the
/// shared directories only at the repository root; a materialized delivery has everything under
/// itself. Nowhere found, `root/rel` as given (realm @nick/craft, node #500).
#[must_use]
pub fn plugin_path(root: &Path, rel: &str) -> PathBuf {
    let rel = rel.trim_start_matches('/');
    let checkout = root
        .ends_with(DELIVERY)
        .then(|| root.ancestors().nth(2))
        .flatten()
        .map(Path::to_path_buf);
    [
        Some(root.to_path_buf()),
        Some(root.join(DELIVERY)),
        checkout,
    ]
    .into_iter()
    .flatten()
    .find(|base| !rel.is_empty() && base.join(rel).exists())
    .unwrap_or_else(|| root.to_path_buf())
    .join(rel)
}

/// The Claude Code delivery inside a checkout.
const DELIVERY: &str = "integrations/claude-code";

/// The craft plugin root at or above `exe`, and the plugin version its manifest names.
#[must_use]
pub fn craft_root_near(exe: &Path) -> Option<(String, Option<String>)> {
    let root = exe.ancestors().find_map(plugin_root_at)?;
    let version = std::fs::read_to_string(root.join(".claude-plugin/plugin.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|m| m.get("version").and_then(Value::as_str).map(str::to_owned));
    Some((root.display().to_string(), version))
}
