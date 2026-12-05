//! The placeholders of one check over several profiles' lens (realm @nick/craft, node #845): each
//! member's values as one — the same value once, what differs said for each language's files —,
//! the rubric and navigation skills of its first line, and the plan's lines.

use super::super::lens::{hot_line, intent_line, repo_rules_line, spec_line};
use super::LensIn;
use crate::content::{ContentError, Vars};
use crate::plan::Plan;

/// The distinct non-empty `parts`, in order, joined by `sep`.
pub(super) fn joined<'a>(parts: impl Iterator<Item = &'a str>, sep: &str) -> String {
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
pub(super) fn one_value(key: &str, langs: &[&str], values: &[&str]) -> String {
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
pub(super) fn merge(langs: &[&str], each: &[Vars]) -> Vars {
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
pub(super) fn load_line(members: &[LensIn<'_>]) -> (String, String) {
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
pub(super) fn plan_lines(plans: &[Plan], langs: &[&str]) -> Result<String, ContentError> {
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
