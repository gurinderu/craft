//! A decision's matches located in the runs: the run whose timestamp it names and the ledger row of its fingerprint,
//! in the JSON form the result keeps — the decision's own keys first, as a JavaScript spread puts them.

use craft_store::js::{Js, Obj};

use super::{Resolved, short};
use crate::external::runs::Run;

/// `String(v)` of a decision's field; `undefined` when it is absent.
fn coerced(m: &Obj, k: &str) -> String {
    m.get(k).map_or_else(
        || "undefined".to_owned(),
        |v| v.to_js_text().to_utf8_lossy(),
    )
}

/// The decided matches, located in the runs (`missing` when the run or its row is not there).
pub fn resolve_matches(matches: &[Js], runs: &[Run], cutoff: f64) -> Vec<Resolved> {
    let empty = Obj::new();
    matches
        .iter()
        .map(|m| {
            let m = m.as_obj().unwrap_or(&empty);
            let fp = m.get("fp").and_then(Js::as_str).map(str::to_owned);
            let rec = coerced(m, "rec");
            let has = |r: &Run| {
                fp.as_ref()
                    .and_then(|fp| r.ledger.iter().find(|x| &x.fp == fp))
                    .cloned()
            };
            let found = runs
                .iter()
                .find(|r| r.ts.starts_with(&rec) && has(r).is_some());
            let mut json = m.clone();
            let Some((run, l)) = found.and_then(|r| Some((r, has(r)?))) else {
                for (k, v) in [
                    ("missing", Js::Bool(true)),
                    ("before", Js::Bool(false)),
                    ("tier", Js::str("")),
                    ("sev", Js::str("")),
                ] {
                    json.set(k, v);
                }
                return Resolved {
                    json,
                    fp,
                    missing: true,
                    before: false,
                    tier: String::new(),
                    sev: String::new(),
                };
            };
            let later: Vec<Js> = runs
                .iter()
                .filter(|r| r.at > run.at)
                .filter_map(|r| {
                    let x = has(r)?;
                    Some(Js::str(format!("{}@i{}:{}", r.ts, r.h_idx, x.disposition)))
                })
                .collect();
            let before = run.at <= cutoff;
            let head = short(run.head.as_deref()).map_or(Js::Null, Js::str);
            #[expect(clippy::cast_precision_loss, reason = "a commit's place in one PR")]
            let h_idx = run.h_idx as f64;
            for (k, v) in [
                ("rec", Js::str(&run.ts)),
                ("head", head),
                ("hIdx", Js::Num(h_idx)),
                ("missing", Js::Bool(false)),
                ("before", Js::Bool(before)),
                ("sev", Js::str(&l.severity)),
                ("tier", Js::str(&l.tier)),
                ("disp", Js::str(&l.disposition)),
                ("title", Js::str(&l.title)),
                ("laterRecords", Js::Arr(later)),
            ] {
                json.set(k, v);
            }
            Resolved {
                json,
                fp,
                missing: false,
                before,
                tier: l.tier,
                sev: l.severity,
            }
        })
        .collect()
}
