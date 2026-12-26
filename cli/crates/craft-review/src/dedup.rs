//! The pool before verification (`integrations/shared/review-dedup.mjs`): the path floor, the mechanical roll-up of
//! low-value rule floods, then the cross-lens dedup — a model pass groups findings that word one
//! defect differently, a deterministic pass groups those at one `file:line` with near-identical
//! titles, and each connected component of both merges into one finding.

mod found;
mod merge;

use serde_json::{Value, json};

use crate::harm::{raise_path_floor, raise_weak_floor};
use crate::profile::Profile;

pub(crate) use found::{GATE, LENS, stamped, with_rounds};
pub(crate) use merge::{MERGED_BY, folded_keys, merge};

/// At most this many findings of one roll-up rule from one lens are kept as they are, as
/// `ROLLUP_MAX`.
const ROLLUP_MAX: usize = 3;

/// A severity's rank, worst first, unknown last, as `SEV_RANK`.
pub(crate) fn sev_rank(f: &Value) -> usize {
    let sev = f.get("severity").and_then(Value::as_str).unwrap_or("");
    ["Critical", "High", "Medium", "Low", "Info"]
        .iter()
        .position(|s| *s == sev)
        .unwrap_or(9)
}

fn text<'a>(f: &'a Value, k: &str) -> &'a str {
    f.get(k).and_then(Value::as_str).unwrap_or("")
}

/// Whether `f`'s rule is one its profile rolls up.
fn rolls_up(f: &Value, profiles: &[Profile]) -> bool {
    let rule = text(f, "ruleId");
    profiles
        .iter()
        .find(|p| p.id == text(f, "profile"))
        .is_some_and(|p| p.rollup_rule_ids.iter().any(|i| i == rule))
}

/// The pool through the path floor, the weak-assertion floor and the roll-up, as
/// `rollupPool(applyPathFloor(pool))` does per profile: a finding is rolled up under its own profile's rules, with its lens's findings of
/// that rule.
/// Beside the pool, each finding the roll-up folds, as `(its key, the key of the finding folding
/// it)` by `key`: the run's task ledger counts a lens's finding by the one it settled as.
#[must_use]
pub(crate) fn prepare(
    pool: &[Value],
    profiles: &[Profile],
    key: &dyn Fn(&Value) -> String,
) -> (Vec<Value>, Vec<(String, String)>) {
    let floored: Vec<Value> = pool
        .iter()
        .map(|f| raise_weak_floor(&raise_path_floor(f)))
        .collect();
    let mut out = Vec::new();
    let mut groups: Vec<(String, Vec<Value>)> = Vec::new();
    for f in floored {
        if !rolls_up(&f, profiles) {
            out.push(f);
            continue;
        }
        let k = format!(
            "{}::{}::{}",
            text(&f, "profile"),
            text(&f, "source"),
            text(&f, "ruleId")
        );
        match groups.iter_mut().find(|(g, _)| *g == k) {
            Some((_, g)) => g.push(f),
            None => groups.push((k, vec![f])),
        }
    }
    let mut folded = Vec::new();
    for (_, g) in groups {
        let (kept, into) = rolled_up(g, key);
        out.extend(kept);
        folded.extend(into);
    }
    (out, folded)
}

/// One roll-up group: as is up to [`ROLLUP_MAX`], else the worst [`ROLLUP_MAX`] and one finding
/// folding the rest; and each folded finding's key to the key of the one folding it.
fn rolled_up(
    mut g: Vec<Value>,
    key: &dyn Fn(&Value) -> String,
) -> (Vec<Value>, Vec<(String, String)>) {
    g.sort_by_key(sev_rank);
    if g.len() <= ROLLUP_MAX {
        return (g, Vec::new());
    }
    let folded = g.split_off(ROLLUP_MAX);
    let Some(rep) = folded.first() else {
        return (g, Vec::new());
    };
    let where_ = folded
        .iter()
        .take(6)
        .map(|f| {
            let file = text(f, "file");
            let line = f.get("line").and_then(Value::as_i64).unwrap_or(0);
            format!("{}:{line}", if file.is_empty() { "?" } else { file })
        })
        .collect::<Vec<_>>()
        .join(", ");
    let rule = text(rep, "ruleId");
    let mut one = rep.as_object().cloned().unwrap_or_default();
    one.insert(
        "title".into(),
        json!(format!(
            "{} — and {} more of the same ({rule})",
            text(rep, "title"),
            folded.len() - 1
        )),
    );
    one.insert("why".into(), json!(format!(
        "{} Repeated {} more times across the diff ({where_}{}); rolled into one finding because per-occurrence reporting of this rule buries the rest of the review. Fix the pattern, not the instance.",
        text(rep, "why"),
        folded.len(),
        if folded.len() > 6 { ", …" } else { "" }
    )));
    let members: Vec<&Value> = folded.iter().collect();
    let one = with_rounds(Value::Object(one), &members);
    let onto = key(&one);
    let into = folded.iter().map(|f| (key(f), onto.clone())).collect();
    g.push(one);
    (g, into)
}

#[cfg(test)]
mod tests;
