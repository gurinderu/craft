//! The whole result as `--json` writes it: `{ projects, prs, unmatchedDecisions }`, each key where the JavaScript
//! command put it.

use std::collections::BTreeMap;

use craft_store::js::Js;

use super::{count, num, obj, short, slice16_js, strings, text};
use crate::external::pr::{Matched, PrMatch};
use crate::external::runs::Run;

fn finding(r: &Matched) -> Js {
    let f = &r.finding;
    let cands = r.cands.iter().map(|c| {
        obj(vec![
            ("rec", Js::str(&c.rec)),
            ("head", text(c.head.as_deref())),
            ("fp", Js::str(&c.fp)),
            ("file", Js::str(&c.file)),
            ("line", num(c.line)),
            ("sev", Js::str(&c.sev)),
            ("tier", Js::str(&c.tier)),
            ("disp", Js::str(&c.disp)),
            ("title", Js::str(&c.title)),
            ("score", Js::Num(c.score)),
            ("before", Js::Bool(c.before)),
        ])
    });
    let mut fields = vec![
        ("id", Js::str(&f.id)),
        ("path", text(f.path.as_deref())),
        ("line", num(f.line)),
        ("sev", text(f.sev.as_deref())),
        ("tier", text(f.tier.as_deref())),
        ("url", text(f.url.as_deref())),
        (
            "round",
            obj(vec![
                ("at", Js::str(&f.round.at)),
                ("head", text(f.round.head.as_deref())),
            ]),
        ),
        ("rounds", Js::Num(f64::from(f.rounds))),
        ("nCands", count(r.n_cands)),
        ("cands", Js::Arr(cands.collect())),
        ("text", Js::Str(slice16_js(&f.body, 700))),
    ];
    let Some(c) = &r.classified else {
        fields.extend([
            ("bucket", Js::Null),
            ("note", Js::Null),
            ("matches", Js::Arr(Vec::new())),
        ]);
        return obj(fields);
    };
    #[expect(clippy::cast_precision_loss, reason = "a commit's place in one PR")]
    let ig = Js::Num(c.ig_idx as f64);
    let at_head = c
        .covered_at_head
        .iter()
        .map(|(rec, head)| obj(vec![("rec", Js::str(rec)), ("head", text(head.as_deref()))]));
    fields.extend([
        ("note", r.note.clone().unwrap_or(Js::Null)),
        ("bucket", Js::str(&c.bucket)),
        ("igIdx", ig),
        ("fixIdx", num(c.fix_idx)),
        ("replies", strings(&c.replies)),
        (
            "matches",
            Js::Arr(c.matches.iter().map(|m| Js::Obj(m.json.clone())).collect()),
        ),
        ("coveredAtHead", Js::Arr(at_head.collect())),
        ("coveredElsewhere", count(c.covered_elsewhere)),
        ("coveredStrongN", count(c.covered_strong)),
    ]);
    obj(fields)
}

#[expect(clippy::cast_precision_loss, reason = "a commit's place in one PR")]
fn run(r: &Run) -> Js {
    let mut fields = vec![
        ("ts", Js::str(&r.ts)),
        ("head", text(short(r.head.as_deref()).as_deref())),
        ("hIdx", Js::Num(r.h_idx as f64)),
    ];
    // An absent verdict is left out, as JSON.stringify leaves out `undefined`.
    if let Some(v) = &r.verdict {
        fields.push(("verdict", v.clone()));
    }
    fields.extend([
        ("scope", Js::str(&r.scope)),
        ("dead", Js::Bool(r.dead)),
        ("delta", Js::Bool(r.delta)),
        ("ledger", count(r.ledger.len())),
    ]);
    obj(fields)
}

fn pr(p: &PrMatch) -> Js {
    let craft_only = p.craft_only.as_ref().map_or(Js::Null, |only| {
        Js::Arr(
            only.iter()
                .map(|c| {
                    obj(vec![
                        ("fp", Js::str(&c.fp)),
                        ("file", Js::str(&c.file)),
                        ("line", num(c.line)),
                        ("sev", Js::str(&c.sev)),
                        ("disp", Js::str(&c.disp)),
                        ("title", Js::str(&c.title)),
                        ("firstRun", Js::str(&c.first_run)),
                    ])
                })
                .collect(),
        )
    });
    obj(vec![
        ("head", Js::str(&p.head)),
        ("headRepository", text(p.head_repo.as_deref())),
        ("byBranch", Js::Bool(p.by_branch)),
        ("commits", count(p.commits)),
        ("reviewers", strings(&p.reviewers)),
        ("marked", Js::Bool(!p.marked.is_empty())),
        ("markedReviewers", strings(&p.marked)),
        ("excluded", count(p.excluded)),
        ("unanchored", count(p.unanchored)),
        ("preExisting", count(p.pre_existing)),
        ("results", Js::Arr(p.results.iter().map(finding).collect())),
        ("runs", Js::Arr(p.runs.iter().map(run).collect())),
        ("deltaRuns", count(p.delta_runs)),
        ("craftOnly", craft_only),
    ])
}

/// `{ projects, prs, unmatchedDecisions }`.
pub fn result(projects: &[String], prs: &BTreeMap<u64, PrMatch>, unmatched: &[String]) -> Js {
    let by_number = prs
        .iter()
        .map(|(n, p)| (n.to_string(), pr(p)))
        .collect::<Vec<_>>();
    let mut o = craft_store::js::Obj::new();
    for (n, p) in by_number {
        o.set(n, p);
    }
    obj(vec![
        ("projects", strings(projects)),
        ("prs", Js::Obj(o)),
        ("unmatchedDecisions", strings(unmatched)),
    ])
}
