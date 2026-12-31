//! Each skill's delivery mark, `skills/deliveries.json`: craft ships a review plugin and a developer plugin from this
//! one `skills/`, and each skill is marked by which carries it — review, developer, or both (realm @nick/craft, node
//! #924). The mark is held whole — every skill marked exactly once, no name without its directory, no other group —
//! and every skill the review loads by name ([`named`]) is marked review or both, so laying the plugins out by the
//! marks ([`carried`]; `--plugin` of `cargo xtask materialize-claude-code`, `materialize-codex` and
//! `materialize-opencode`) never drops a rubric silently.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;

use serde_json::Value;

use super::scan::Scan;
use super::{Report, SKILLS, inventory};
use crate::js;
use crate::plugins;

mod binary;
mod files;
mod host;
mod named;

#[cfg(test)]
pub use files::skill_files;
#[cfg(test)]
pub use host::ROOTS as HOST_ROOTS;
#[cfg(test)]
pub use named::named_in_string;
pub use named::{BINARY, HOST, Named, PROMPTS, listed, unescape_js_delims};

pub const MARKS: &str = "skills/deliveries.json";
/// The groups a skill is marked by, in the file's order.
pub const GROUPS: [&str; 3] = ["review", "both", "developer"];
/// The group only the review plugin carries.
const REVIEW: &str = "review";
/// The group only the developer plugin carries: no skill the review loads by name may be in it.
const DEVELOPER: &str = "developer";

/// The plugins that carry a skill of `groups`.
pub fn plugins_of(groups: &[&str]) -> Vec<&'static str> {
    let mut out = Vec::new();
    if groups.iter().any(|g| *g != DEVELOPER) {
        out.push(plugins::REVIEW);
    }
    if groups.iter().any(|g| *g != REVIEW) {
        out.push(plugins::DEVELOPER);
    }
    out
}

/// Each skill's groups as the file lists them, a skill listed twice in one group counted twice.
pub type Marks = BTreeMap<String, Vec<&'static str>>;

/// The marks `text` lists, with the problems of its form: not an object of the three groups, a group that is not a
/// sorted list of names.
pub fn read_marks(text: &str) -> (Marks, Vec<String>) {
    let mut marks = Marks::new();
    let value: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => return (marks, vec![format!("not JSON: {e}")]),
    };
    let Some(groups) = value.as_object() else {
        return (marks, vec!["not an object of groups".to_owned()]);
    };
    let mut problems: Vec<String> = groups
        .keys()
        .filter(|k| !GROUPS.contains(&k.as_str()))
        .map(|k| format!("unknown group `{k}` — a skill is marked review, both or developer"))
        .collect();
    for group in GROUPS {
        let Some(list) = groups.get(group).and_then(Value::as_array) else {
            problems.push(format!("no list `{group}`"));
            continue;
        };
        let mut listed: Vec<&str> = Vec::new();
        for item in list {
            match item.as_str() {
                Some(name) => listed.push(name),
                None => problems.push(format!("`{group}` holds {item}, not a skill name")),
            }
        }
        if !listed.is_sorted() {
            problems.push(format!("`{group}` is not sorted"));
        }
        for name in listed {
            marks.entry(name.to_owned()).or_default().push(group);
        }
    }
    (marks, problems)
}

/// The marks the checkout at `root` holds, none where they cannot be read: [`check`] says so.
pub fn marks(root: &Path) -> Marks {
    js::read(&root.join(MARKS)).map_or_default(|text| read_marks(&text).0)
}

/// The skills `plugin` carries by the marks of the checkout at `root`, sorted; refused while a mark is malformed, a
/// skill unmarked or a mark no skill's, so a tree laid by them never misses one silently.
pub fn carried(root: &Path, plugin: &str) -> Result<Vec<String>, String> {
    let read = |rel: &str, e: io::Error| format!("{rel}: {e}");
    let text = js::read(&root.join(MARKS)).map_err(|e| read(MARKS, e))?;
    let skills = inventory::skills(&root.join(SKILLS)).map_err(|e| read(SKILLS, e))?;
    let (marks, mut problems) = read_marks(&text);
    problems.extend(mark_problems(&marks, &skills));
    if !problems.is_empty() {
        return Err(format!("{MARKS}: {}", problems.join("; ")));
    }
    let of_plugin = |groups: &[&str]| plugins_of(groups).contains(&plugin);
    Ok(marks
        .into_iter()
        .filter(|(_, groups)| of_plugin(groups))
        .map(|(skill, _)| skill)
        .collect())
}

/// Every skill marked exactly once, and every mark a skill's.
pub fn mark_problems(marks: &Marks, skills: &[String]) -> Vec<String> {
    let mut out: Vec<String> = skills
        .iter()
        .filter(|s| !marks.contains_key(*s))
        .map(|s| {
            format!(
                "skill `{s}` carries no delivery mark — list it under review, both or developer"
            )
        })
        .collect();
    for (name, groups) in marks {
        if groups.len() > 1 {
            out.push(format!(
                "skill `{name}` is marked {} times ({}) — each skill is marked once",
                groups.len(),
                groups.join(", ")
            ));
        }
        if !skills.contains(name) {
            out.push(format!(
                "`{name}` is marked, but skills/{name} holds no SKILL.md"
            ));
        }
    }
    out
}

/// Each named skill the review's delivery would not carry, as `(place, problem)`.
pub fn named_problems(marks: &Marks, named: &[Named]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for n in named {
        let skill = &n.skill;
        let problem = match marks.get(skill) {
            None => format!(
                "names the skill `{skill}`, which no delivery marks — a skill the review loads by name is marked review or both in {MARKS}"
            ),
            Some(groups) if groups.iter().all(|g| *g == DEVELOPER) => format!(
                "names the skill `{skill}`, which only the developer delivery carries — a skill the review loads by name is marked review or both in {MARKS}"
            ),
            Some(_) => continue,
        };
        out.push((n.place.clone(), problem));
    }
    out
}

/// The marks held whole, every skill the review loads by name held in its delivery, and the references of the texts it
/// is named in resolved.
pub fn check(scan: &Scan<'_>, report: &mut Report) {
    let Some(text) = scan.read(Path::new(MARKS), MARKS, report) else {
        return;
    };
    let (marks, form) = read_marks(&text);
    report.fail(MARKS, form);
    report.fail(MARKS, mark_problems(&marks, scan.skills));
    let all = named::all(scan, &marks, report);
    for (place, problem) in named_problems(&marks, &all) {
        report.fail(&place, [problem]);
    }
}

#[cfg(test)]
mod tests;
