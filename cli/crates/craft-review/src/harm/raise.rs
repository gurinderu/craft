//! The raise of a confirmed finding whose verified harm is must-fix (realm @nick/craft,
//! nodes #407, #1047): the verifier is shown the harms a finding claims and says which one the
//! code shows.

use serde_json::Value;

use super::{INTENT_UNMET, REPO_RULE, ceiling, level_rank, note, rule_cited, text};

/// A harm a finding claims: its level, and that claim's own harm text and cited rule.
#[derive(Debug, Clone)]
struct Claim {
    level: String,
    harm: Option<String>,
    repo_rule: Option<Value>,
}

/// The harms a verifier may confirm on `f`: those it [`claims`], and `intent-unmet` for a weak
/// assertion the test-promise rule was read for (realm @nick/craft, node #619).
fn verifiable(f: &Value) -> Vec<Claim> {
    let mut cs = claims(f);
    if super::test_gap::promised(f) && !cs.iter().any(|c| c.level == INTENT_UNMET) {
        cs.push(Claim {
            level: INTENT_UNMET.to_owned(),
            harm: Some(super::test_gap::PROMISE_HARM.to_owned()),
            repo_rule: None,
        });
        cs.sort_by_key(|c| level_rank(&c.level));
    }
    cs
}

/// The harms `f` claims, worst first, one per known level: its `harmClaims`, or its own.
fn claims(f: &Value) -> Vec<Claim> {
    let own = [f.clone()];
    let raw = f
        .get("harmClaims")
        .and_then(Value::as_array)
        .map_or(&own[..], Vec::as_slice);
    union(raw)
}

impl Claim {
    /// The claim as a finding's `harmClaims` entry carries it.
    fn to_value(&self) -> Value {
        let mut m = serde_json::Map::new();
        m.insert("harmLevel".into(), Value::String(self.level.clone()));
        if let Some(h) = &self.harm {
            m.insert("harm".into(), Value::String(h.clone()));
        }
        if let Some(r) = &self.repo_rule {
            m.insert("repoRule".into(), r.clone());
        }
        Value::Object(m)
    }
}

/// The distinct harms `members` claim between them, worst first, as `groupClaims`.
pub(crate) fn group_claims<'a>(members: impl IntoIterator<Item = &'a Value>) -> Vec<Value> {
    let raw: Vec<Value> = members
        .into_iter()
        .flat_map(|m| claims(m).iter().map(Claim::to_value).collect::<Vec<_>>())
        .collect();
    union(&raw).iter().map(Claim::to_value).collect()
}

/// How many distinct harms `f` claims.
pub(crate) fn claim_count(f: &Value) -> usize {
    claims(f).len()
}

/// Whether any harm `f` claims could make it must-fix, as `mayBeMustFix`.
pub(crate) fn may_be_must_fix(f: &Value) -> bool {
    claims(f).iter().any(must_fix)
}

/// The claim levels from `claims` that [`panel_harm`] can act on (worst first, deduplicated):
/// [`NO_LEVEL`] (`"none"`) is only reachable in `panel_harm` as a `blocks_intent` fallthrough when
/// `intent-unmet` is also present; otherwise `"none"` votes are discarded in `backed` and can never
/// be returned.
fn effective_levels(claims: &[Claim]) -> Vec<&str> {
    let has_intent = claims.iter().any(|c| c.level == INTENT_UNMET);
    claims
        .iter()
        .map(|c| c.level.as_str())
        .filter(|&l| l != NO_LEVEL || has_intent)
        .collect()
}

/// Finalized worst-first severity rank of `v` under `strict` mode when [`panel_harm`] confirms
/// `confirmed` (`None` = unraised, `Some(level)` = raised on `level`).
fn finalized_rank(v: &Value, confirmed: Option<&str>, strict: bool) -> usize {
    let raised = confirmed.map_or_else(|| v.clone(), |level| raise(v, level));
    crate::dedup::sev_rank(&super::cap_and_hold(&raised, strict))
}

/// Whether `host` dominates `f` across every outcome that [`panel_harm`] + `finalize_in` can
/// produce, under both `strict = false` and `strict = true`.
///
/// A judged `host` (`Tier::of(host) != Tier::Unverified`) is not re-verified or raised again, so
/// its stored severity rank must dominate `f`'s unraised and every per-claim raised rank. An
/// unverified `host` dominates `f` when either:
/// - `host`'s weakest possible outcome (unraised or any effective claim) is at least as severe as
///   `f`'s strongest possible outcome (universal dominance — handles claimless `f` and
///   unconditionally stronger `host` without split-panel hazards), or
/// - `host` and `f` have the exact same [`effective_levels`] (so `panel_harm` returns the identical
///   `Option<String>` on every 1-, 2-, 3-, or 4-vote panel) and `host` dominates `f` unraised and
///   on every level in that shared set.
pub fn claims_cover(host: &Value, f: &Value) -> bool {
    let f_claims = verifiable(f);
    let f_eff = effective_levels(&f_claims);
    if crate::report::Tier::of(host) != crate::report::Tier::Unverified {
        let host_rank = crate::dedup::sev_rank(host);
        return [false, true].into_iter().all(|strict| {
            std::iter::once(None)
                .chain(f_eff.iter().copied().map(Some))
                .all(|lvl| host_rank <= finalized_rank(f, lvl, strict))
        });
    }
    let h_claims = verifiable(host);
    let h_eff = effective_levels(&h_claims);
    let same_levels = h_eff == f_eff;
    [false, true].into_iter().all(|strict| {
        let h_base = finalized_rank(host, None, strict);
        let f_base = finalized_rank(f, None, strict);
        let host_worst = h_eff.iter().fold(h_base, |w, &lvl| {
            w.max(finalized_rank(host, Some(lvl), strict))
        });
        let f_best = f_eff.iter().fold(f_base, |b, &lvl| {
            b.min(finalized_rank(f, Some(lvl), strict))
        });
        host_worst <= f_best
            || (same_levels
                && h_base <= f_base
                && h_eff.iter().all(|&lvl| {
                    finalized_rank(host, Some(lvl), strict) <= finalized_rank(f, Some(lvl), strict)
                }))
    })
}

/// One claim per known level, worst first; at a level, one citing its rule wins.
fn union(raw: &[Value]) -> Vec<Claim> {
    let mut by: Vec<Claim> = Vec::new();
    for c in raw {
        let Some(level) = text(c, "harmLevel").filter(|l| ceiling(l).is_some()) else {
            continue;
        };
        let repo_rule = c.get("repoRule").cloned();
        // One claim per level; one that cites its rule wins over one that does not.
        if let Some(i) = by.iter().position(|h| h.level == level) {
            if by.get(i).is_some_and(|h| h.repo_rule.is_some()) || repo_rule.is_none() {
                continue;
            }
            by.remove(i);
        }
        by.push(Claim {
            level: level.to_owned(),
            harm: text(c, "harm").map(str::to_owned),
            repo_rule,
        });
    }
    by.sort_by_key(|c| level_rank(&c.level));
    by
}

fn must_fix(c: &Claim) -> bool {
    let level = if c.level == REPO_RULE && !rule_cited(c.repo_rule.as_ref()) {
        "none"
    } else {
        c.level.as_str()
    };
    ceiling(level) == Some("Critical")
}

/// The answer that names no level: `none` (or, from an older answer, null or nothing) confirms none.
const NO_LEVEL: &str = "none";

/// The harm a panel confirmed on `f` (`panelHarm`): the worst claim a strict majority of the
/// shaped votes support, a vote naming a claim (`confirmedHarmLevel`, when `harmSupported` is true)
/// supporting it and every lesser one. Only a named level is confirmed, not an effect; a vote that
/// says the behaviour is intended (`behaviourIntended`) or a narrow corner case (`narrowEdgeCase`)
/// backs no `intent-unmet`, every other level as it names (realm @nick/craft, nodes #407, #1047).
pub(crate) fn panel_harm(f: &Value, votes: &[&Value]) -> Option<String> {
    let cs = verifiable(f);
    if cs.is_empty() || votes.is_empty() {
        return None;
    }
    let backed: Vec<(usize, bool)> = votes
        .iter()
        .filter(|v| v.get("harmSupported").and_then(Value::as_bool) == Some(true))
        .filter_map(|v| {
            let named = text(v, "confirmedHarmLevel").filter(|n| *n != NO_LEVEL)?;
            let blocks_intent = v.get("behaviourIntended").and_then(Value::as_bool) == Some(true)
                || v.get("narrowEdgeCase").and_then(Value::as_bool) == Some(true);
            cs.iter()
                .any(|c| c.level == named)
                .then(|| (level_rank(named), blocks_intent))
        })
        .collect();
    let need = votes.len() / 2 + 1;
    cs.iter()
        .find(|c| {
            let rank = level_rank(&c.level);
            backed
                .iter()
                .filter(|(b, blocks_intent)| {
                    *b <= rank && !(*blocks_intent && c.level == INTENT_UNMET)
                })
                .count()
                >= need
        })
        .map(|c| c.level.clone())
}

/// A confirmed `f` after its harm `level` was verified: it shows that claim, and goes to High
/// from Medium or below when that harm is must-fix — but a weak assertion, or any test gap on
/// `intent-unmet`, is held to should-fix and goes to Medium from Low or Info (realm @nick/craft,
/// nodes #527, #619, #1047).
pub(crate) fn raise(f: &Value, level: &str) -> Value {
    let Some(claim) = verifiable(f).into_iter().find(|c| c.level == level) else {
        return f.clone();
    };
    let mut out = f.as_object().cloned().unwrap_or_default();
    out.insert("harmLevel".into(), Value::String(claim.level.clone()));
    out.remove("harm");
    out.remove("repoRule");
    if let Some(h) = &claim.harm {
        out.insert("harm".into(), Value::String(h.clone()));
    }
    if let Some(r) = &claim.repo_rule {
        out.insert("repoRule".into(), r.clone());
    }
    let severity = text(f, "severity").unwrap_or("").to_owned();
    let held_weak = super::test_gap::is_weak(f);
    let held_gap_intent = super::test_gap::is_missing(f) && claim.level == INTENT_UNMET;
    let held = held_weak || held_gap_intent;
    let to = match severity.as_str() {
        _ if !must_fix(&claim) => None,
        "Medium" | "Low" | "Info" if !held => Some("High"),
        // Past the arm above, a Low or Info is a held test gap.
        "Low" | "Info" => Some(super::test_gap::WEAK_CEILING),
        _ => None,
    };
    if let Some(to) = to {
        out.insert("severity".into(), Value::String(to.into()));
        let held = if held_weak {
            ", a weak assertion held to should-fix"
        } else if held_gap_intent {
            ", a test gap held to should-fix on intent-unmet"
        } else {
            ""
        };
        note(
            &mut out,
            &format!(
                "raised to {to} from {severity}: verified harm — a verifier confirmed the {level} harm, which is must-fix{held}"
            ),
        );
    }
    Value::Object(out)
}

#[cfg(test)]
#[path = "raise_tests.rs"]
mod tests;
