//! What a lens prompt is rendered from, as the read ledger digests it (realm @nick/craft, node
//! #89): the inputs that do not follow from the head and range a round read, so a lens reading the
//! same files again is known to read them under the same instructions. A round narrows only at the
//! prior round's head and range, which the shadow compares exactly ([`crate::read::shadow`]), so
//! the inputs computed from the repository there alone — the diff's base and range, the design
//! seed, the prose list, the change's spec — leave the digest. The consumers list and the metrics
//! table leave these inputs too, as rendered: they name the run directory's file; the digest takes
//! the list itself instead, which a graph that answered one round and not the next, or a time
//! bound, makes differ at one head ([`crate::read::brief_digest`]).
//! Left out too: what the ledger keeps per file (the files, their memory records, their slice); the
//! re-review framing, which frames the same read rather than asking another; this run's model text
//! (the scout's intent, hot files and wording of the repository rules, whose files the digest
//! takes by their blobs instead, and the ALREADY-FOUND list); and the external sources' block,
//! whose checkout paths are this run's — the digest takes each system at its revision instead.

use super::PromptContext;
use super::lens::{LensIn, base_label, judging_vars, lens_spec, negative_space_vars, range};
use crate::content::{ContentError, Vars, vars};
use crate::plan::Plan;
use crate::profile::Profile;

/// The inputs a lens prompt is rendered from that the brief leaves out.
const APART: &[&str] = &[
    // Kept per file by the read ledger.
    "memory",
    "pathspec",
    "slice",
    // Framing.
    "reReview",
    // This run's model text.
    "alreadyFound",
    "intent",
    "plan",
    "repoRules",
    // Computed from the repository at the head and range the shadow compares exactly.
    "base",
    "design",
    // Name the run directory's file: the digest takes the list itself.
    "consumers",
    "metrics",
    "prose",
    "range",
    "spec",
    // Its checkout paths are this run's: each system at its revision is digested instead.
    "sources",
];

/// The inputs `lens` of `profile` is rendered from under `plan`, over the part `pathspec` names.
///
/// # Errors
/// When the lens is not the profile's or a content file is missing.
pub fn briefing(
    ctx: &PromptContext,
    (profile, lens): (&Profile, &str),
    plan: &Plan,
    pathspec: &str,
) -> Result<Vars, ContentError> {
    let at = LensIn {
        profile,
        lens,
        plan,
        pathspec,
        prior: "",
    };
    let spec = lens_spec(&at)?;
    let mut v = if spec.metrics {
        vars([
            ("base", base_label(ctx)?),
            ("range", range(ctx)),
            ("project", ctx.graph_project.clone()),
            (
                "metrics",
                crate::complexity::lens_table(&ctx.consumers, profile, pathspec),
            ),
        ])
    } else if lens == "negative-space" {
        negative_space_vars(ctx, (profile, spec), plan, "")?
    } else {
        judging_vars(ctx, &at, spec, String::new(), None)?
    };
    v.retain(|k, _| !APART.contains(&k.as_str()));
    Ok(v)
}
