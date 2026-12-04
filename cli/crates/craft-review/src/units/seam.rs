//! The coordinator's dispositions (`integrations/shared/unit-seam.mjs`; realm @nick/craft, #315, #321): which
//! pooled findings an open cross-unit question named, what the coordinator did with each, and the
//! report's list of what it set aside — a finding never leaves a review silently.

use craft_store::js::JsStr;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::tool::title_key_of;

/// How many dependent findings the coordinator confirmed, dropped and turned into seam findings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    pub confirm: usize,
    pub drop: usize,
    pub convert: usize,
}

/// A finding the coordinator took out of the pool before verification, with its why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetAside {
    pub action: String,
    pub lens: String,
    pub title: String,
    pub file: String,
    pub line: i64,
    pub severity: String,
    pub why: String,
}

fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// One finding's identity for a disposition: the lens that raised it, its file and its title; empty
/// for no title.
#[must_use]
pub fn dependent_key(lens: &str, file: &str, title: &str) -> String {
    let t = title_key_of(title);
    if t.is_empty() {
        return String::new();
    }
    format!("{lens}|{}|{t}", file.js_trim().to_lowercase())
}

/// The key of the finding a question or disposition names.
fn named_key(q: &Value) -> String {
    dependent_key(
        text(q, "lens"),
        text(q, "findingFile"),
        text(q, "findingTitle"),
    )
}

/// The keys a pooled finding answers to: one for the lens that filed it (`source`) and one for each
/// other lens that filed the very same finding (`sources`, kept by the rounds' exact-copy merge).
fn pooled_keys(f: &Value) -> Vec<String> {
    let (file, title) = (text(f, "file"), text(f, "title"));
    let others = f
        .get("sources")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    std::iter::once(text(f, "source"))
        .chain(others.filter_map(Value::as_str))
        .map(|lens| dependent_key(lens, file, title))
        .filter(|k| !k.is_empty())
        .collect()
}

/// The dispositions that name a finding an open question named, by that finding's key: the action
/// and its why; an unknown action is ignored, and a later disposition of one finding wins.
fn named_dispositions(
    dispositions: &[Value],
    dependent: &[Value],
) -> BTreeMap<String, (String, String)> {
    let named: BTreeSet<String> = dependent
        .iter()
        .map(named_key)
        .filter(|k| !k.is_empty())
        .collect();
    let mut out: BTreeMap<String, (String, String)> = BTreeMap::new();
    for d in dispositions {
        let (action, key) = (text(d, "action"), named_key(d));
        if !named.contains(&key) || !matches!(action, "confirm" | "drop" | "convert") {
            continue;
        }
        // As the engine's: a drop or convert once given is not undone by a later confirm.
        if action == "confirm" && out.contains_key(&key) {
            continue;
        }
        out.insert(key, (action.to_owned(), text(d, "why").to_owned()));
    }
    out
}

/// What the dispositions `decided` say of the pooled finding `f`: none when none names it; a drop
/// or convert of any lens it was filed under over a confirm.
fn verdict_of<'a>(
    f: &Value,
    decided: &'a BTreeMap<String, (String, String)>,
) -> Option<&'a (String, String)> {
    let hits: Vec<&(String, String)> = pooled_keys(f)
        .iter()
        .filter_map(|k| decided.get(k))
        .collect();
    hits.iter()
        .find(|(action, _)| action != "confirm")
        .or(hits.first())
        .copied()
}

/// The coordinator's dispositions applied to `pool`, for the findings an open question named
/// (`dependent`): `drop` and `convert` take the finding out (a converted one comes back as the seam
/// finding the coordinator reports), `confirm` keeps it; a disposition naming any other finding, or
/// an unknown action, is ignored. A disposition matches a pooled finding filed by its lens under
/// `source` or under `sources`, and each finding a disposition matched is counted once, under the
/// action that won — unlike `applyDispositions` in `integrations/shared/unit-seam.mjs`, which matches `source`
/// alone and counts every disposition it reads, so a drop of the second lens's exact copy left the
/// finding in the pool and still counted.
#[must_use]
pub fn apply(
    pool: Vec<Value>,
    dispositions: &[Value],
    dependent: &[Value],
) -> (Vec<Value>, Counts, Vec<SetAside>) {
    let decided = named_dispositions(dispositions, dependent);
    let mut counts = Counts::default();
    let mut set_aside = Vec::new();
    let mut kept = Vec::new();
    for f in pool {
        let Some((action, why)) = verdict_of(&f, &decided) else {
            kept.push(f);
            continue;
        };
        match action.as_str() {
            "confirm" => {
                counts.confirm += 1;
                kept.push(f);
                continue;
            }
            "drop" => counts.drop += 1,
            _ => counts.convert += 1,
        }
        set_aside.push(SetAside {
            action: action.clone(),
            lens: text(&f, "source").to_owned(),
            title: text(&f, "title").to_owned(),
            file: text(&f, "file").to_owned(),
            line: f.get("line").and_then(Value::as_i64).unwrap_or(0),
            severity: text(&f, "severity").to_owned(),
            why: why.clone(),
        });
    }
    (kept, counts, set_aside)
}

/// The report's section for what the coordinator set aside (`seamSetAsideSection`), empty when
/// nothing was.
#[must_use]
pub fn section<'a>(set_aside: impl Iterator<Item = &'a SetAside>) -> String {
    let rows: Vec<String> = set_aside
        .map(|s| {
            // What the lenses and the coordinator wrote, plain on the report.
            let or = |v: &'a str, d: &'a str| crate::plain::plain(if v.is_empty() { d } else { v });
            format!(
                "- {} · {} · `{}:{}` · {} · {} — {}",
                or(&s.action, "?"),
                or(&s.severity, "?"),
                or(&s.file, "?"),
                s.line,
                or(&s.lens, "?"),
                or(&s.title, ""),
                or(&s.why, "(no why given)")
            )
        })
        .collect();
    if rows.is_empty() {
        return String::new();
    }
    format!(
        "\n\n## Set aside by the seam pass (unitScope)\nThese candidates were taken out before verification: an open cross-unit question named each, and the seam pass answered it — `drop` (its premise is false) or `convert` (reported as a seam finding instead). Not verified; listed so none leaves the review silently.\n{}",
        rows.join("\n")
    )
}

#[cfg(test)]
mod tests;
