//! The pairs the match judge did not see — past its bound, or of a record whose title it would
//! not read whole: such a pair sets nothing aside, not even by its title, and the report names the
//! pairs and their records (realm @nick/craft, node #987).

use serde_json::Value;

use super::super::super::PriorDecision;
use super::super::super::judge::{self, PAIRS_MAX};
use super::super::super::matching::Plan;
use super::named;

/// What becomes of the findings of the pairs past the judge's bound.
const CUT_KEPT: &str = "no record sets a finding aside by a pair the judge did not see, not even by its title, so these findings stay raised unless another of their records answers one — outright, by the judge, or by its title on a pair the judge was asked about and gave no verdict on";

/// The finding named as a note names a cut pair, with its record.
fn cut_name(f: &Value, d: &PriorDecision) -> String {
    format!("{} ~ {}", judge::finding_name(f), d.id)
}

/// Why the pairs of a record whose title is too long to hand a judge whole were not judged.
const LONG_HOW: &str = "a judge is handed a record's title whole or not at all, since a clipped one may lose the clause that narrows it; shorten the title to its claim";

/// The line naming the pairs past the bound (`long` false) or of a record whose title is too long
/// for a judge (`long` true), `how` why the pairs it saw were chosen past the bound.
pub(super) fn cut_line(
    findings: &[Value],
    ds: &[PriorDecision],
    cut: &[(usize, usize)],
    (long, how): (bool, &str),
) -> String {
    let head = if long {
        format!(
            "{} disputed record–finding pair(s) whose record's title is over {} chars were not judged — {LONG_HOW}",
            cut.len(),
            judge::TITLE_MAX
        )
    } else {
        format!(
            "{} disputed record–finding pair(s) past the judge's bound of {PAIRS_MAX} were not judged — {how}",
            cut.len()
        )
    };
    body(findings, ds, cut, &head)
}

/// The cut line after its `head`: the pairs named, then how many findings they are over and the
/// records not judged against them, named.
fn body(findings: &[Value], ds: &[PriorDecision], cut: &[(usize, usize)], head: &str) -> String {
    let names: Vec<String> = cut
        .iter()
        .filter_map(|&(fi, di)| Some(cut_name(findings.get(fi)?, ds.get(di)?)))
        .collect();
    let mut fs: Vec<usize> = cut.iter().map(|p| p.0).collect();
    fs.sort_unstable();
    fs.dedup();
    let mut records: Vec<String> = Vec::new();
    for d in cut.iter().filter_map(|&(_, di)| ds.get(di)) {
        if !records.contains(&d.id) {
            records.push(d.id.clone());
        }
    }
    format!(
        "{head}; {CUT_KEPT}: {}; over {} finding(s), the {} record(s) not judged against them: {}",
        named(&names),
        fs.len(),
        records.len(),
        named(&records)
    )
}

/// `p` without the candidates of finding `fi` past the judge's bound (`cut`): a pair the judge
/// did not see is not matched by the title rule either.
pub(super) fn uncut(fi: usize, p: &Plan, cut: &[(usize, usize)]) -> Plan {
    Plan {
        sure: p.sure.clone(),
        disputed: p
            .disputed
            .iter()
            .copied()
            .filter(|&di| !cut.contains(&(fi, di)))
            .collect(),
    }
}
