//! One lens list of a profile merged over its base's (realm @nick/craft, nodes #552, #845). A lens
//! of the profile naming a base lens's id says what it does with it:
//! - `"refine": <brief>` keeps the base's brief, the general requirements, and adds its own as a
//!   refinement for the profile's files only; every other key it names overrides the base's, a
//!   `null` clearing it, and the rest is the base's;
//! - `"replace": true` drops the base's lens and takes its place whole — the only way to drop a
//!   general requirement, besides `exclude`, which drops the lens.
//!
//! Neither is refused, as is either on a lens the base lacks, a `replace` that is no boolean, a
//! refinement naming a brief too, a refined metrics lens (its brief is its whole prompt), a lens
//! moved between the roster and the floors, a lens the profile names twice, and a result that flips
//! `metrics` or drops the base lens's own rubric.

use serde_json::{Map, Value};

use super::{bad, lens_id};
use crate::content::ContentError;

mod onto;
use onto::onto;

const REFINE: &str = "refine";
const REPLACE: &str = "replace";

/// The profile merging, and what its refinements are for: its language and its files.
pub(super) struct Refiner<'a> {
    id: &'a str,
    lang: &'a str,
    files: Vec<String>,
}

impl<'a> Refiner<'a> {
    /// The profile `id` whose JSON, its base's keys merged in, is `own`: its files are the diff
    /// globs its lenses read — its own or, it naming none, its base's — unquoted, or, there being
    /// none, the suffixes and names it detects.
    pub(super) fn of(id: &'a str, own: &'a Map<String, Value>) -> Self {
        let strings = |v: Option<&Value>| -> Vec<String> {
            v.and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        };
        let unquote = |g: &str| {
            g.strip_prefix('\'')
                .and_then(|g| g.strip_suffix('\''))
                .unwrap_or(g)
                .to_owned()
        };
        let mut files: Vec<String> = strings(own.get("diffGlobs"))
            .iter()
            .map(|g| unquote(g))
            .collect();
        if files.is_empty() {
            let detect = own.get("detect");
            files = strings(detect.and_then(|d| d.get("suffixes")))
                .iter()
                .map(|s| format!("*{s}"))
                .chain(strings(detect.and_then(|d| d.get("names"))))
                .collect();
        }
        let lang = own.get("lang").and_then(Value::as_str).unwrap_or("");
        Self { id, lang, files }
    }
}

/// The profile's own lenses, `lenses` and `floorLenses` together, each named once.
pub(super) fn named_once(id: &str, own: &[&[Value]]) -> Result<(), ContentError> {
    let mut seen: Vec<&str> = Vec::new();
    for lid in own.iter().copied().flatten().map(lens_id) {
        if seen.contains(&lid) {
            return Err(bad(id, format!("lens {lid:?} is named twice")));
        }
        seen.push(lid);
    }
    Ok(())
}

/// One lens list: `base` less `excluded`, each of `own` refining or replacing its id in place, or
/// appended; `other` is the base's other list, which no lens of `own` may take an id from.
pub(super) fn merge(
    who: &Refiner<'_>,
    (base, other): (&[Value], &[Value]),
    own: &[Value],
    excluded: &[String],
) -> Result<Vec<Value>, ContentError> {
    let mut out: Vec<Value> = base
        .iter()
        .filter(|l| !excluded.iter().any(|x| x == lens_id(l)))
        .cloned()
        .collect();
    for l in own {
        let lid = lens_id(l);
        if other.iter().any(|o| lens_id(o) == lid) {
            return Err(bad(
                who.id,
                format!("lens {lid:?} moves between lenses and floorLenses of its base"),
            ));
        }
        match out.iter_mut().find(|o| lens_id(o) == lid) {
            Some(slot) => *slot = onto(who, slot, l)?,
            None if l.get(REFINE).is_some() || l.get(REPLACE).is_some() => {
                return Err(bad(
                    who.id,
                    format!("lens {lid:?} refines or replaces a lens its base lacks"),
                ));
            }
            None => out.push(l.clone()),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
