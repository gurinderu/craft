//! The report's line on a delta read across a merge (realm @nick/craft, node #923).

/// The paragraph saying where a delta read across a merge starts ([`crate::git::across`]): its
/// synthetic base, the files conflicted at it and the seam files; or that the merge's commits
/// stayed in it. Empty for every other run.
pub(super) fn paragraph(d: &crate::git::Diff) -> String {
    let short = |sha: &str| sha.get(..12).unwrap_or(sha).to_owned();
    // The refs and paths the repository chose, every control spelled (realm @nick/craft, node #884).
    let v = super::shown;
    let Some(a) = &d.across else {
        return String::new();
    };
    if a.synthetic.is_empty() {
        return format!(
            "Delta base: `{}`, the merge `{}` of `{}` not taken out ({}): the delta includes every commit that merge brought, not only the branch's own change.\n\n",
            v(&d.base),
            short(&a.merge),
            v(&a.parent),
            a.fallback
        );
    }
    let found = if a.trunk.is_empty() {
        String::new()
    } else {
        format!(" (found on `{}`)", v(&a.trunk))
    };
    let mut out = format!(
        "Delta base: the synthetic commit `{}`, the reviewed `{}` with `{}`{found} merged in (merged by `{}`), so the delta holds only the branch's own change since `{}`.",
        a.synthetic,
        v(&d.base),
        v(&a.parent),
        short(&a.merge),
        v(&d.base)
    );
    if a.trunk.is_empty() {
        out.push_str(" Origin's default branch could not be found, so the merged parent was taken as the trunk's because the reviewed commit is not its ancestor: a branch of the branch's own forked before the review would be taken out the same way.");
    }
    let ticked = |f: &String| format!("`{}`", v(f));
    if !a.conflicted.is_empty() {
        let files: Vec<String> = a.conflicted.iter().map(ticked).collect();
        out.push_str(&format!(
            " Conflicted in that merge, kept with their markers, so the branch's resolution was reviewed: {}.",
            files.join(", ")
        ));
    }
    if !a.seams.is_empty() {
        let files: Vec<String> = a
            .seams
            .iter()
            .map(|f| format!("`{}` (`{}`)", v(f), v(&a.main_change(&d.base, f))))
            .collect();
        out.push_str(&format!(
            " Seam files, changed by both the branch and the merged side, whose change the lenses read as context only: {}.",
            files.join(", ")
        ));
    }
    out.push_str("\n\n");
    out
}

/// The paragraph naming the prior findings still standing in files a round over the fix commits did
/// not read: its lenses never looked at them again, only their adjudicators did, if any (realm
/// @nick/craft, node #982). Empty for any other round, and when there are none.
pub(super) fn outside(state: &crate::state::RunState) -> String {
    use crate::rereview::{Fate, Unread};
    if state.context.re_review != crate::prompts::ReScope::Fixes {
        return String::new();
    }
    let files = &state.diff.files;
    let lines: Vec<String> = state
        .chain
        .priors
        .iter()
        .filter(|p| !matches!(p.fate, Fate::Resolved | Fate::Retired | Fate::SetAside))
        .filter(|p| !p.row.file.is_empty() && !files.contains(&p.row.file))
        .map(|p| super::rereview::unread_line(&Unread::of(&p.row)))
        .collect();
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "Earlier findings outside this delta, not re-read by its lenses ({}):\n{}\n",
        lines.len(),
        lines.concat()
    )
}

#[cfg(test)]
mod tests;
