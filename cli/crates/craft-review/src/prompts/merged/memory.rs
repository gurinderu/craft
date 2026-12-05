//! What one check's memory block shows, read the way its prompt renders it (realm @nick/craft,
//! nodes #845, #874): over the same pathspec, through the same choice of records.

use super::super::units::slice_pathspec;
use super::{LensIn, PromptContext, joined, merged_spec, union_slice};
use crate::content::ContentError;
use crate::units::Slice;

/// The pathspec the check over `members` reads: its slice's files when sliced, else every
/// member's own.
pub(super) fn check_pathspec(members: &[LensIn<'_>], slice: Option<&Slice>) -> String {
    match slice {
        Some(s) => slice_pathspec(s),
        None => joined(members.iter().map(|m| m.pathspec), " "),
    }
}

/// The ids of the records the prompt of the check over `members` (over `slices` when sliced)
/// shows in its memory block, the withheld ones not among them; none for a lens whose prompt
/// carries no block — a metrics lens, the negative-space lens.
///
/// # Errors
/// When no member is given or a member's lens is not its profile's.
pub fn merged_memory_shown(
    ctx: &PromptContext,
    members: &[LensIn<'_>],
    slices: Option<&[&Slice]>,
) -> Result<Vec<String>, ContentError> {
    let Some(first) = members.first() else {
        return Ok(Vec::new());
    };
    if merged_spec(members)?.metrics || first.lens == "negative-space" {
        return Ok(Vec::new());
    }
    let slice = slices.map(union_slice);
    let pathspec = check_pathspec(members, slice.as_ref());
    Ok(crate::memory::lens_shown(
        &ctx.memory,
        &pathspec,
        first.lens,
    ))
}
