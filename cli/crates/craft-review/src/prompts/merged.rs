//! One check of a lens over several profiles' parts of the change (realm @nick/craft, node #845):
//! the profiles' dispatches of a lens they share over one part are one task, whose prompt holds the
//! lens's brief once, then each profile's refinement for its own files; what differs between the
//! profiles — the language, the rubric, the navigation skill, the rule-ID line, the plan's lines —
//! is said for each language's files, and what only one of them carries (the CONSUMERS block, the
//! mutants line) is carried once. A single profile's prompt is the one it always was: the prompt
//! parity cases hold every lens of theirs, rendered through here, to the lens's own prompt.

use super::lens::{
    hot_line, intent_line, judging_vars, lens_spec, metrics_body, negative_space_vars,
    repo_rules_line, spec_line,
};
use super::units::{directory_blocks, slice_pathspec, slice_plan};
use super::{LensIn, PromptContext, repo_directive, slice_lens_prompt};
use crate::content::{self, ContentError, Vars};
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
    let pathspec = match &slice {
        Some(s) => slice_pathspec(s),
        None => joined(members.iter().map(|m| m.pathspec), " "),
    };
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

/// The distinct non-empty `parts`, in order, joined by `sep`.
fn joined<'a>(parts: impl Iterator<Item = &'a str>, sep: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for p in parts.filter(|p| !p.is_empty()) {
        if !seen.contains(&p) {
            seen.push(p);
        }
    }
    seen.join(sep)
}

/// Each member's non-empty `values`, said for its language's files, one a line.
fn labelled(langs: &[&str], values: &[&str]) -> String {
    langs
        .iter()
        .zip(values)
        .filter(|(_, v)| !v.is_empty())
        .map(|(lang, v)| format!("For the {lang} files: {v}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The members' values of one placeholder as one: the same value once; else the languages joined,
/// what only some carry once, a surface each said for its files, and anything else said for each
/// language's files.
fn one_value(key: &str, langs: &[&str], values: &[&str]) -> String {
    let first = values.first().copied().unwrap_or_default();
    if values.iter().all(|v| *v == first) {
        return first.to_owned();
    }
    match key {
        "lang" => joined(values.iter().copied(), " and "),
        "consumers" | "sources" | "mutants" | "lsp" => values
            .iter()
            .find(|v| !v.is_empty())
            .copied()
            .unwrap_or_default()
            .to_owned(),
        "navUse" => values
            .iter()
            .find(|v| **v != "Use")
            .copied()
            .unwrap_or(first)
            .to_owned(),
        "design" => joined(values.iter().copied(), "\n"),
        "rubricSkill" => joined(values.iter().copied(), " or "),
        "newSurface" | "shapeUses" => langs
            .iter()
            .zip(values)
            .map(|(lang, v)| format!("{v} (in the {lang} files)"))
            .collect::<Vec<_>>()
            .join("; "),
        _ => labelled(langs, values),
    }
}

/// The members' placeholders merged one by one ([`one_value`]).
fn merge(langs: &[&str], each: &[Vars]) -> Vars {
    let Some(first) = each.first() else {
        return Vars::new();
    };
    first
        .keys()
        .map(|k| {
            let values: Vec<&str> = each
                .iter()
                .map(|v| v.get(k).map_or("", String::as_str))
                .collect();
            (k.clone(), one_value(k, langs, &values))
        })
        .collect()
}

/// The rubric and navigation skills of the lens template's first line ("Load the {rubricSkill}
/// skill for the rubric{navLoad}."): one rubric when the members share it, else each for its
/// language's files; each navigation skill, for its language's files when not every member loads it.
fn load_line(members: &[LensIn<'_>]) -> (String, String) {
    let rubrics: Vec<(&str, &str)> = members
        .iter()
        .map(|m| (m.profile.rubric_of(m.lens), m.profile.lang.as_str()))
        .collect();
    let (mut rubric, mut nav) = (String::new(), String::new());
    match rubrics.split_last() {
        Some(((last, lang), rest)) if rest.iter().any(|(r, _)| r != last) => {
            for (r, l) in rest {
                rubric.push_str(&format!(
                    "{r} skill for the rubric of the {l} files and the "
                ));
            }
            rubric.push_str(last);
            nav.push_str(&format!(" of the {lang} files"));
        }
        Some(((last, _), _)) => rubric.push_str(last),
        None => {}
    }
    let first_nav = members.first().map(|m| m.profile.nav_skill.as_str());
    let shared = members
        .iter()
        .all(|m| Some(m.profile.nav_skill.as_str()) == first_nav);
    let loading = members.iter().filter(|m| !m.profile.nav_skill.is_empty());
    for m in loading.take(if shared { 1 } else { members.len() }) {
        nav.push_str(&format!(
            " and the {} skill for context expansion",
            m.profile.nav_skill
        ));
        if !shared {
            nav.push_str(&format!(" of the {} files", m.profile.lang));
        }
    }
    (rubric, nav)
}

/// The plan's lines of one check: the change's spec once; the intent, the hot files and the
/// repository's rules once when the members' plans agree, else each for its language's files.
fn plan_lines(plans: &[Plan], langs: &[&str]) -> Result<String, ContentError> {
    let line = |f: &dyn Fn(&Plan) -> Result<String, ContentError>| -> Result<String, ContentError> {
        let values = plans.iter().map(f).collect::<Result<Vec<_>, _>>()?;
        let refs: Vec<&str> = values.iter().map(String::as_str).collect();
        Ok(one_value("plan", langs, &refs))
    };
    let spec = plans
        .first()
        .map(spec_line)
        .transpose()?
        .unwrap_or_default();
    Ok(format!(
        "{}\n{spec}\n{}\n{}",
        line(&|p| Ok(intent_line(&p.intent)))?,
        line(&|p| Ok(hot_line(p)))?,
        line(&|p| repo_rules_line(&p.repo_rules))?
    ))
}

#[cfg(test)]
mod tests;
