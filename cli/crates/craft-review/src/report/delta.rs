//! The report's line on a delta read across a merge (realm @nick/craft, node #923).

/// The paragraph saying where a delta read across a merge starts ([`crate::git::across`]): its
/// synthetic base, the files conflicted at it and the seam files; or that the merge's commits
/// stayed in it. Empty for every other run.
pub(super) fn paragraph(d: &crate::git::Diff) -> String {
    let short = |sha: &str| sha.get(..12).unwrap_or(sha).to_owned();
    let Some(a) = &d.across else {
        return String::new();
    };
    if a.synthetic.is_empty() {
        return format!(
            "Delta base: `{}`, the merge `{}` of `{}` not taken out ({}): the delta includes every commit that merge brought, not only the branch's own change.\n\n",
            d.base,
            short(&a.merge),
            a.parent,
            a.fallback
        );
    }
    let mut out = format!(
        "Delta base: the synthetic commit `{}`, the reviewed `{}` with `{}` merged in (merged by `{}`), so the delta holds only the branch's own change since `{}`.",
        a.synthetic,
        d.base,
        a.parent,
        short(&a.merge),
        d.base
    );
    let ticked = |f: &String| format!("`{f}`");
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
            .map(|f| format!("`{f}` (`{}`)", a.main_change(&d.base, f)))
            .collect();
        out.push_str(&format!(
            " Seam files, changed by both the branch and the merged side, whose change the lenses read as context only: {}.",
            files.join(", ")
        ));
    }
    out.push_str("\n\n");
    out
}

#[cfg(test)]
mod tests;
