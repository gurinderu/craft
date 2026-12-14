//! What a lens prompt is rendered from, as the read ledger digests it (realm @nick/craft, node
//! #89): the inputs that come from the repository or craft's content, so a lens reading the same
//! files again is known to read them under the same instructions. Left out: what the ledger keeps
//! apart — the files it reads (each file's blob), the memory records over them (each file's
//! digest), its slice of them —; the re-review framing, which frames the same read rather than
//! asking another; and this run's model text — the scout's intent, its hot files and its naming of
//! the repository rules (whose files the digest takes by their blobs instead) and the
//! ALREADY-FOUND list the round's own pool fills.

use super::PromptContext;
use super::lens::{LensIn, base_label, judging_vars, lens_spec, negative_space_vars, range};
use crate::content::{ContentError, Vars, vars};
use crate::plan::Plan;
use crate::profile::Profile;

/// The inputs a lens prompt is rendered from that the brief leaves out.
const APART: [&str; 5] = ["alreadyFound", "memory", "pathspec", "reReview", "slice"];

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
    // The plan as the repository gives it: the scout's own words left out.
    let plan = &Plan {
        intent: String::new(),
        churn: Vec::new(),
        repo_rules: Vec::new(),
        ..plan.clone()
    };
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
