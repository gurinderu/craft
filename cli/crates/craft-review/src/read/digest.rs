//! The digests a read entry carries: what its lens was briefed by, and the memory records over each
//! file it read.

use std::path::Path;

use serde_json::json;
use sha2::{Digest, Sha256};

use crate::plan::Plan;
use crate::profile::Profile;
use crate::prompts::PromptContext;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The digest of what `lens` of `profile` is briefed by under `plan`, over the part `pathspec`
/// names, by what does not follow from the head and range it read: the template its prompt is
/// rendered from, its brief with its refinements, its rubric skill, craft's version, its profile,
/// whether the run is strict, each external system at its revision, the repository rules by
/// `rules` — each file's path and blob ([`rule_sources`]) — and the rest of its prompt's inputs
/// that craft's content or the run's options give ([`crate::prompts::briefing`]). Empty when the
/// lens is not the profile's or a content file is missing.
#[must_use]
pub fn brief_digest(
    ctx: &PromptContext,
    (profile, lens): (&Profile, &str),
    plan: &Plan,
    pathspec: &str,
    rules: &[(String, String)],
) -> String {
    let Some(spec) = profile.lens(lens) else {
        return String::new();
    };
    let template = if spec.metrics {
        Ok(spec.brief.clone())
    } else if lens == "negative-space" {
        crate::content::text("lens-negative-space")
    } else {
        crate::content::text("lens")
    };
    let inputs = crate::prompts::briefing(ctx, (profile, lens), plan, pathspec);
    let (Ok(template), Ok(brief), Ok(inputs)) = (template, spec.brief_text(), inputs) else {
        return String::new();
    };
    let version = ctx.craft_version.as_deref().unwrap_or_default();
    let systems: Vec<(&str, &str)> = ctx
        .sources
        .prepared
        .iter()
        .map(|p| (p.system.as_str(), p.rev.as_str()))
        .collect();
    let exact = (&profile.id, ctx.strict, rules, systems);
    let briefed = json!([
        template,
        brief,
        profile.rubric_of(lens),
        version,
        exact,
        inputs
    ]);
    hex(&Sha256::digest(briefed.to_string().as_bytes()))
}

/// Each of `paths`, the repository rules a plan names (repository-relative), with its blob at
/// `head` in the repository at `top`; one git has no blob for, with the digest of its content in
/// the working tree (`file:<sha256>`), or nothing when it cannot be read.
#[must_use]
pub fn rule_sources(top: &Path, head: &str, paths: &[String]) -> Vec<(String, String)> {
    let names: Vec<&str> = paths.iter().map(String::as_str).collect();
    let blobs = super::blobs::at(top, head, &names);
    let mut out: Vec<(String, String)> = paths
        .iter()
        .map(|p| {
            let source = blobs.by_path.get(p).cloned().unwrap_or_else(|| {
                std::fs::read(top.join(p))
                    .map(|b| format!("file:{}", hex(&Sha256::digest(&b))))
                    .unwrap_or_default()
            });
            (p.clone(), source)
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The digest of the memory records over `file` among those the lenses were handed; empty when
/// none holds it.
#[must_use]
pub fn memory_digest(slot: &crate::memory::Slot, file: &str) -> String {
    let mut held: Vec<_> = slot
        .records
        .iter()
        .filter(|r| r.files.iter().any(|f| f == file))
        .map(|r| {
            json!([
                r.id, r.kind, r.title, r.reason, r.scope, r.link, r.when, r.lens
            ])
        })
        .collect();
    if held.is_empty() {
        return String::new();
    }
    held.sort_by_key(ToString::to_string);
    hex(&Sha256::digest(json!(held).to_string().as_bytes()))
}

#[cfg(test)]
#[path = "digest_tests.rs"]
mod tests;
