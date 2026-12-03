//! One lens of a profile over its base's lens of the same id: refined, or replaced whole, and
//! checked to keep what makes the base's run the way it does ([`super`]).

use serde_json::{Map, Value, json};

use super::super::{bad, lens_id};
use super::{REFINE, REPLACE, Refiner};
use crate::content::ContentError;

/// The base's lens `base` as the profile's `own` of its id leaves it.
pub(super) fn onto(who: &Refiner<'_>, base: &Value, own: &Value) -> Result<Value, ContentError> {
    let lid = lens_id(own);
    let replace = match own.get(REPLACE) {
        None => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => {
            return Err(bad(
                who.id,
                format!("lens {lid:?} says replace, but not true or false"),
            ));
        }
    };
    let merged = match (own.get(REFINE), replace) {
        (Some(_), true) => {
            return Err(bad(
                who.id,
                format!("lens {lid:?} both refines and replaces its base's"),
            ));
        }
        (None, true) => {
            let mut whole = own.clone();
            if let Some(o) = whole.as_object_mut() {
                o.remove(REPLACE);
            }
            whole
        }
        (Some(brief), false) => refined(who, base, own, brief)?,
        (None, false) => {
            return Err(bad(
                who.id,
                format!(
                    "lens {lid:?} redeclares its base's: refine it (\"refine\": its own brief) \
                     or replace it whole (\"replace\": true)"
                ),
            ));
        }
    };
    compatible(who.id, base, &merged)?;
    Ok(merged)
}

/// `base` with the keys `own` names over its own and `brief` added as a refinement for the
/// profile's files.
fn refined(
    who: &Refiner<'_>,
    base: &Value,
    own: &Value,
    brief: &Value,
) -> Result<Value, ContentError> {
    let lid = lens_id(own);
    let why = if !brief.is_string() {
        "its refine must name a brief"
    } else if own.get("brief").is_some() {
        "names a brief beside refine: the base's brief stays, its own is the refinement"
    } else if flag(base, "metrics") {
        "refines a metrics lens, whose brief is its whole prompt: replace it whole"
    } else if who.files.is_empty() {
        "refines its base's, but its profile names no files for the refinement"
    } else {
        ""
    };
    if !why.is_empty() {
        return Err(bad(who.id, format!("lens {lid:?} {why}")));
    }
    let mut out: Map<String, Value> = base.as_object().cloned().unwrap_or_default();
    for (k, v) in own.as_object().into_iter().flatten() {
        if matches!(k.as_str(), "id" | REFINE | "refinements") {
            continue;
        }
        if v.is_null() {
            out.remove(k);
        } else {
            out.insert(k.clone(), v.clone());
        }
    }
    let refinement = json!({"lang": who.lang, "files": who.files, "brief": brief});
    match out.get_mut("refinements").and_then(Value::as_array_mut) {
        Some(list) => list.push(refinement),
        None => {
            out.insert("refinements".to_owned(), Value::Array(vec![refinement]));
        }
    }
    Ok(Value::Object(out))
}

fn flag(l: &Value, key: &str) -> bool {
    l.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// What the profile leaves of a base lens keeps what makes it run the way it does: `metrics` (a
/// metrics lens's brief is its whole prompt, its findings and verifier are other) and the base
/// lens's own rubric.
fn compatible(id: &str, base: &Value, merged: &Value) -> Result<(), ContentError> {
    let lid = lens_id(merged);
    if flag(base, "metrics") != flag(merged, "metrics") {
        return Err(bad(
            id,
            format!("lens {lid:?} leaves its base's with metrics flipped"),
        ));
    }
    if let Some(rubric) = base.get("rubric").filter(|r| !r.is_null())
        && merged.get("rubric") != Some(rubric)
    {
        return Err(bad(
            id,
            format!("lens {lid:?} leaves its base's without its rubric {rubric}"),
        ));
    }
    Ok(())
}
