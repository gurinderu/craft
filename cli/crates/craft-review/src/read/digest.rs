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
/// `rules` — each file's path and blob ([`rule_sources`]) —, the consumers list where its prompt
/// carries it or its metrics table ([`consumers_part`]), and the rest of its prompt's inputs that
/// craft's content or the run's options give ([`crate::prompts::briefing`]). Empty when the lens
/// is not the profile's or a content file is missing.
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
    let mut briefed = vec![
        json!(template),
        json!(brief),
        json!(profile.rubric_of(lens)),
        json!(version),
        json!(exact),
        json!(inputs),
    ];
    if profile.id == crate::consumers::PROFILE || spec.metrics {
        briefed.push(consumers_part(&ctx.consumers));
    }
    hash_briefed(&briefed)
}

pub(super) fn hash_briefed(briefed: &[serde_json::Value]) -> String {
    hex(&Sha256::digest(json!(briefed).to_string().as_bytes()))
}

/// The consumers list as a lens is briefed by it — its consumers block (the Rust profile's lenses)
/// or its metrics table: what the list was built from (the code graph answered or why not, a stale
/// index among the reasons), what it cut (unasked, truncated, unlisted, unsearched, capped) and its
/// lines, the metrics read beside them — everything but the run directory's file it is kept in and
/// the report's word that the graph's answer was an earlier run's of this head, which the lens is
/// not told. None of it follows from the head and range alone when the graph is asked: it may
/// answer one round and not the next, and a time bound cut one round's list; a run of a head
/// whose answer was kept takes it as it is (realm @nick/craft, node #89).
fn consumers_part(c: &crate::consumers::Consumers) -> serde_json::Value {
    let mut v = serde_json::to_value(c).unwrap_or_default();
    if let Some(o) = v.as_object_mut() {
        o.remove("file");
        o.remove("graphReused");
    }
    v
}

/// The digest of the one prompt a task over several profiles was given, from each member's brief
/// in the task's order; empty when any of them is, a brief that could not be named.
#[must_use]
pub(super) fn merged(briefs: &[&str]) -> String {
    if briefs.iter().any(|b| b.is_empty()) {
        return String::new();
    }
    hex(&Sha256::digest(json!(briefs).to_string().as_bytes()))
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
