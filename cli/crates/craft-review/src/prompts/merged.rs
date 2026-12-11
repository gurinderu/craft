//! One check of a lens over several profiles' parts of the change (realm @nick/craft, node #845):
//! the profiles' dispatches of a lens they share over one part are one task, whose prompt holds the
//! lens's brief once, then each profile's refinement for its own files; what differs between the
//! profiles — the language, the rubric, the navigation skill, the rule-ID line, the plan's lines —
//! is said for each language's files, and what only one of them carries (the CONSUMERS block, the
//! mutants line) is carried once. A single profile's prompt is the one it always was: the prompt
//! parity cases hold every lens of theirs, rendered through here, to the lens's own prompt.

use super::lens::{judging_vars, lens_spec, metrics_body, negative_space_vars};
use super::units::{directory_blocks, slice_plan};
use super::{LensIn, PromptContext, repo_directive, slice_lens_prompt};
use crate::content::{self, ContentError};
use crate::plan::Plan;
use crate::profile::Lens;
use crate::units::Slice;

/// The prompt of one check over `members` — each a profile's lens over its part, all of one lens —,
/// over the directory slices `slices` of one key when sliced, one for each member.
///
/// # Errors
/// When no member is given, a member's lens is not its profile's, a content file is missing or a
/// placeholder has no value.
pub fn merged_lens_prompt(
    ctx: &PromptContext,
    members: &[LensIn<'_>],
    slices: Option<&[&Slice]>,
) -> Result<String, ContentError> {
    // One profile's lens over a slice is its own prompt: a unit batch's is confined. Unsliced, one
    // member renders through the merge as it always rendered.
    if let ([one], Some([slice])) = (members, slices) {
        return slice_lens_prompt(ctx, one, slice);
    }
    let first = members
        .first()
        .ok_or_else(|| ContentError::UnknownFile("the members of a merged lens".into()))?;
    let spec = merged_spec(members)?;
    let slice = slices.map(union_slice);
    let plans: Vec<Plan> = members
        .iter()
        .map(|m| match slice {
            Some(_) => slice_plan(m.plan),
            None => m.plan.clone(),
        })
        .collect();
    let pathspec = check_pathspec(members, slice.as_ref());
    let langs: Vec<&str> = members.iter().map(|m| m.profile.lang.as_str()).collect();
    let body = if spec.metrics {
        let parts: Vec<_> = members.iter().map(|m| (m.profile, m.pathspec)).collect();
        let table = crate::complexity::lens_table_over(&ctx.consumers, &parts);
        metrics_body(ctx, &spec, &pathspec, table)?
    } else if first.lens == "negative-space" {
        let each = members
            .iter()
            .zip(&plans)
            .map(|(m, plan)| negative_space_vars(ctx, (m.profile, lens_spec(m)?), plan, m.prior))
            .collect::<Result<Vec<_>, _>>()?;
        let mut v = merge(&langs, &each);
        v.insert("brief".into(), spec.brief_text()?);
        content::prompt("lens-negative-space", &v)?
    } else {
        // Each member's own placeholders; its plan's lines are the check's, below.
        let each = members
            .iter()
            .zip(
                slices
                    .unwrap_or_default()
                    .iter()
                    .map(Some)
                    .chain(std::iter::repeat(None)),
            )
            .map(|(m, own)| {
                let (block, consumers) = match own {
                    Some(s) => {
                        let (b, c) = directory_blocks(ctx, m, s)?;
                        (b, Some(c))
                    }
                    None => (String::new(), None),
                };
                judging_vars(ctx, m, lens_spec(m)?, block, consumers)
            })
            .collect::<Result<Vec<_>, _>>()?;
        let mut v = merge(&langs, &each);
        let (rubric, nav) = load_line(members);
        v.insert("rubricSkill".into(), rubric);
        v.insert("navLoad".into(), nav);
        v.insert("brief".into(), spec.brief_text()?);
        // One memory block over every member's files, capped as one lens's (realm @nick/craft,
        // node #874): each member's, said for its language, would repeat the records shared.
        let memory = crate::memory::lens_block(&ctx.memory, &pathspec, first.lens)?;
        v.insert("memory".into(), memory);
        // One prose block over the check's pathspec, of the member that reads prose: each member's,
        // over its whole part, would name prose outside a slice.
        let prose = members
            .iter()
            .map(|m| super::prose::block(ctx, m.profile, m.lens, &pathspec))
            .find(|b| !matches!(b, Ok(s) if s.is_empty()))
            .transpose()?
            .unwrap_or_default();
        v.insert("prose".into(), prose);
        v.insert("pathspec".into(), pathspec);
        v.insert("plan".into(), plan_lines(&plans, &langs)?);
        if let Some(s) = &slice {
            v.insert("slice".into(), directory_blocks(ctx, first, s)?.0);
        }
        content::prompt("lens", &v)?
    };
    Ok(format!("{}{body}", repo_directive(&ctx.repo)))
}

/// The lens the check runs: the first member's, with every member's refinements, each once, in the
/// members' order — the brief they share stays once.
fn merged_spec(members: &[LensIn<'_>]) -> Result<Lens, ContentError> {
    let mut spec: Option<Lens> = None;
    for m in members {
        let own = lens_spec(m)?;
        match spec.as_mut() {
            None => spec = Some(own.clone()),
            Some(s) => {
                for r in &own.refinements {
                    if !s.refinements.contains(r) {
                        s.refinements.push(r.clone());
                    }
                }
            }
        }
    }
    spec.ok_or_else(|| ContentError::UnknownFile("the members of a merged lens".into()))
}

/// One directory slice of the members' slices of one key: their files, each once.
fn union_slice(slices: &[&Slice]) -> Slice {
    let mut files: Vec<String> = Vec::new();
    for f in slices.iter().flat_map(|s| &s.files) {
        if !files.contains(f) {
            files.push(f.clone());
        }
    }
    Slice::loose(
        slices.first().map(|s| s.key.clone()).unwrap_or_default(),
        files,
    )
}

mod memory;
mod vars;
use memory::check_pathspec;
pub use memory::merged_memory_shown;
use vars::{joined, load_line, merge, plan_lines};

#[cfg(test)]
mod memory_tests;
#[cfg(test)]
mod tests;
