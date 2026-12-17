//! The pairs past the match judge's bound: a pair the judge did not see sets nothing aside, not
//! even by its title, and the report names the pairs and their records (realm @nick/craft, node
//! #987).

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

/// The cut line (`cut` the pairs past the bound, ranked): how many pairs, the pairs named, then
/// how many findings they are over and the records not judged against them, named.
pub(super) fn cut_line(
    findings: &[Value],
    ds: &[PriorDecision],
    cut: &[(usize, usize)],
    how: &str,
) -> String {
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
        "{} disputed record–finding pair(s) past the judge's bound of {PAIRS_MAX} were not judged — {how}; {CUT_KEPT}: {}; over {} finding(s), the {} record(s) not judged against them: {}",
        cut.len(),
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
