//! A profile's own lenses, `lenses` and `floorLenses` together, checked before any merge — a root
//! profile's as an extending one's: each names an id, none names one twice, and a `replace` one
//! says is true or false.

use serde_json::{Map, Value};

use super::{LISTS, bad, lens_id, lenses_of};
use crate::content::ContentError;

/// Refuses what `own`, the profile `id` as written, says wrong of its own lenses.
pub(super) fn checked(id: &str, own: &Map<String, Value>) -> Result<(), ContentError> {
    let all: Vec<Value> = LISTS.iter().flat_map(|k| lenses_of(own, k)).collect();
    if all
        .iter()
        .any(|l| !l.get("id").is_some_and(Value::is_string))
    {
        return Err(bad(id, "a lens names no id"));
    }
    let mut seen: Vec<&str> = Vec::new();
    for l in &all {
        let lid = lens_id(l);
        if seen.contains(&lid) {
            return Err(bad(id, format!("lens {lid:?} is named twice")));
        }
        seen.push(lid);
        if l.get(super::lenses::REPLACE)
            .is_some_and(|r| !r.is_boolean())
        {
            return Err(bad(
                id,
                format!("lens {lid:?} says replace, but not true or false"),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
