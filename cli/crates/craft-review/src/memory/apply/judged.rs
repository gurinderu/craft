//! Every finding matched to the record that answers it, with the match judge's verdicts
//! (`matchFindings`, `surePairsToAsk`, `askJudge` in `prior-decision-match.mjs` (the JavaScript the binary replaced); realm
//! @nick/craft, nodes #230, #236, #282): the candidate pairs ranked and cut at the judge's bound,
//! then the outright matches the split will raise again, asked about `violates` only; a pair the
//! judge gave no verdict falls back to the title rule, one past its bound sets nothing aside
//! (node #987), and what it could not decide is named.

use std::collections::BTreeMap;

use serde_json::Value;

use super::super::PriorDecision;
use super::super::bounds;
use super::super::judge::{self, CUT_NAMED_MAX, PAIRS_MAX, Verdict};
use super::super::matching::{self, Match, Plan};

#[cfg(test)]
mod bound_tests;

/// What becomes of the findings of the pairs past the judge's bound (realm @nick/craft, node #987).
const CUT_KEPT: &str = "no record sets a finding aside by a pair the judge did not see, so these findings stay raised unless a record answers one outright or the judge matched it to another record";
const FALLBACK: &str = "not matched unless a near-verbatim title answers them (for a tool finding naming no rule only a tool record with the same title, near its line when lines compare), the rest raised normally";
/// How the pairs the judge saw were chosen past its bound, and how to need it less.
const CUT_HOW: &str = "judged first were the findings on the reviewed paths and the priors re-adjudicated, then the pairs whose record can set the finding aside (a Medium or Low finding, or a High a human's decision answers) before those its severity raises again whatever the record says (a Critical, or a High no human decided), then each finding's closest record before any finding's second, severity ordering the findings within each of those; to need the judge less, record decisions with the finding's file as scope, its line and its lens (they then match outright), or review a narrower path (path=<dir>)";
/// The same, for a run given no reviewed paths (triage): the pairs ranked by the records alone.
const CUT_HOW_PATHLESS: &str = "no reviewed paths are given here, so judged first were the pairs whose record can set the finding aside (a Medium or Low finding, or a High a human's decision answers) before those its severity raises again whatever the record says (a Critical, or a High no human decided), then each finding's closest record before any finding's second, severity ordering the findings within each of those; to need the judge less, record decisions with the finding's file as scope, its line and its lens (they then match outright), or review a narrower path (path=<dir>)";

/// The pairs the judge is asked about, as (finding, record) indices: the candidates first, ranked
/// and cut at the bound, then the re-raised outright matches in the room left.
#[derive(Debug, Clone, Default)]
pub(in crate::memory) struct Asked {
    /// Every candidate pair, ranked: those past `disputed` were cut.
    ranked: Vec<(usize, usize)>,
    pub pairs: Vec<(usize, usize)>,
    /// How many of `pairs` are candidates.
    disputed: usize,
    notes: Vec<String>,
    /// No reviewed paths were given to rank by.
    pathless: bool,
}

impl Asked {
    /// The pairs for `plans`, `reraised` saying of an outright match whether the split raises it
    /// again.
    /// Past the bound the pairs of findings on the reviewed `focus` paths go first, then each
    /// finding's best candidate before any finding's second ([`bounds::spread`]).
    pub(in crate::memory) fn new(
        findings: &[Value],
        ds: &[PriorDecision],
        plans: &[Plan],
        reraised: &dyn Fn(usize, usize) -> bool,
        focus: &[String],
    ) -> Self {
        let mut ranked: Vec<(usize, usize)> = plans
            .iter()
            .enumerate()
            .flat_map(|(fi, p)| p.disputed.iter().map(move |&di| (fi, di)))
            .collect();
        let rank = |&(fi, di): &(usize, usize)| match (findings.get(fi), ds.get(di)) {
            (Some(f), Some(d)) => matching::pair_rank(f, d),
            _ => u8::MAX,
        };
        ranked.sort_by_key(rank);
        // The same test as `pair_rank`: a High a human's decision answers is among the pairs a
        // record can set aside (realm @nick/craft, node #602).
        let severe = |fi: usize, di: usize| match (findings.get(fi), ds.get(di)) {
            (Some(f), Some(d)) => u8::from(matching::reraised_by_rank(f, d)),
            _ => 1,
        };
        let ranked = bounds::spread(ranked, PAIRS_MAX, findings, focus, &severe);
        let sent = ranked.len().min(PAIRS_MAX);
        let mut pairs: Vec<(usize, usize)> = ranked.iter().take(sent).copied().collect();
        let sure: Vec<(usize, usize)> = plans
            .iter()
            .enumerate()
            .filter_map(|(fi, p)| Some((fi, p.sure.as_ref()?.at)))
            .filter(|&(fi, di)| reraised(fi, di))
            .collect();
        let room = PAIRS_MAX - sent;
        let mut notes = Vec::new();
        if sure.len() > room {
            notes.push(format!("{} re-raised matched pair(s) past the judge's bound were not asked whether the code goes against the record", sure.len() - room));
        }
        pairs.extend(sure.into_iter().take(room));
        Self {
            ranked,
            pairs,
            disputed: sent,
            notes,
            pathless: focus.is_empty(),
        }
    }
}

/// What the matching made of every finding: its match, the record its code goes against, and the
/// notes and refusals.
#[derive(Debug, Clone, Default)]
pub(in crate::memory) struct Matched {
    pub matches: Vec<Option<Match>>,
    /// The first record (by index) the judge says each finding's code goes against, and why.
    against: BTreeMap<usize, (usize, String)>,
    pub notes: Vec<String>,
    pub refused: Vec<String>,
}

impl Matched {
    /// The record finding `fi`'s code goes against, when no record answers it.
    pub(in crate::memory) fn contradiction(&self, fi: usize) -> Option<&(usize, String)> {
        match self.matches.get(fi) {
            Some(Some(_)) => None,
            _ => self.against.get(&fi),
        }
    }

    /// The record finding `fi`'s code goes against, matched or not: for one raised again.
    pub(in crate::memory) fn violation(&self, fi: usize) -> Option<&(usize, String)> {
        self.against.get(&fi)
    }
}

/// The finding named as a note names a cut pair, with its record.
fn cut_name(f: &Value, d: &PriorDecision) -> String {
    format!("{} ~ {}", judge::finding_name(f), d.id)
}

/// The cut line (`cut` the pairs past the bound): how many pairs, findings and records, the pairs
/// and the records named.
fn cut_line(findings: &[Value], ds: &[PriorDecision], cut: &[(usize, usize)], how: &str) -> String {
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

/// Names the first [`CUT_NAMED_MAX`] of `names` and counts the rest.
fn named(names: &[String]) -> String {
    let more = names.len().saturating_sub(CUT_NAMED_MAX);
    let shown: Vec<&str> = names
        .iter()
        .take(CUT_NAMED_MAX)
        .map(String::as_str)
        .collect();
    let tail = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    format!("{}{tail}", shown.join(", "))
}

/// The verdicts read, and the refusals for what the judge did not decide (`askJudge`).
fn verdicts(
    asked: &Asked,
    answer: Option<&Value>,
    refused: &mut Vec<String>,
) -> BTreeMap<usize, Verdict> {
    let Some(v) = judge::read(answer, asked.pairs.len(), "same") else {
        refused.push(if asked.disputed == 0 {
            format!("the match judge died or answered unreadably — {} re-raised match(es) not asked whether the code goes against the record", asked.pairs.len())
        } else {
            format!("the match judge died or answered unreadably — {} disputed record–finding pair(s) {FALLBACK}", asked.disputed)
        });
        return BTreeMap::new();
    };
    let unjudged = asked.disputed - v.keys().filter(|i| **i < asked.disputed).count();
    if unjudged > 0 {
        refused.push(format!("the match judge returned no verdict for {unjudged} disputed record–finding pair(s) — {FALLBACK}"));
    }
    v
}

/// Matches every finding of `findings` under `plans`, `answer` the judge's answer when it was
/// asked (`None`: it gave none).
pub(in crate::memory) fn matched(
    findings: &[Value],
    ds: &[PriorDecision],
    plans: &[Plan],
    asked: &Asked,
    answer: Option<&Value>,
) -> Matched {
    let mut out = Matched {
        notes: asked.notes.clone(),
        ..Matched::default()
    };
    let cut: Vec<(usize, usize)> = asked.ranked.iter().skip(asked.disputed).copied().collect();
    if !cut.is_empty() {
        let how = if asked.pathless {
            CUT_HOW_PATHLESS
        } else {
            CUT_HOW
        };
        out.refused.push(cut_line(findings, ds, &cut, how));
    }
    let v = if asked.pairs.is_empty() {
        BTreeMap::new()
    } else {
        verdicts(asked, answer, &mut out.refused)
    };
    let mut by_finding: BTreeMap<usize, BTreeMap<usize, Verdict>> = BTreeMap::new();
    for (i, (fi, di)) in asked.pairs.iter().enumerate() {
        let Some(verdict) = v.get(&i) else { continue };
        if i < asked.disputed {
            by_finding
                .entry(*fi)
                .or_default()
                .insert(*di, verdict.clone());
        }
        if verdict.violates && !out.against.contains_key(fi) {
            out.against.insert(*fi, (*di, verdict.why.clone()));
        }
    }
    if !v.is_empty() {
        out.notes.push(note(&v, asked, out.against.len()));
    }
    out.matches = findings
        .iter()
        .zip(plans)
        .enumerate()
        .map(|(fi, (f, p))| matching::resolve(f, ds, &uncut(fi, p, &cut), by_finding.get(&fi)))
        .collect();
    let plain = titleless(findings, asked, &by_finding, &out.matches);
    if !plain.is_empty() {
        let names: Vec<String> = plain
            .iter()
            .filter_map(|&fi| findings.get(fi).map(judge::finding_name))
            .collect();
        out.refused.push(format!("{} tool finding(s) naming no rule had a candidate record the judge gave no verdict on and no tool record with the same title — raised (such a finding is set aside only by the same title or by the judge, never by shared title words): {}", plain.len(), named(&names)));
    }
    out
}

/// The judge's note (`judgeNote`).
fn note(v: &BTreeMap<usize, Verdict>, asked: &Asked, violating: usize) -> String {
    let disputed: Vec<&Verdict> = v
        .iter()
        .filter(|(i, _)| **i < asked.disputed)
        .map(|(_, v)| v)
        .collect();
    let same = disputed.iter().filter(|v| v.same).count();
    let sure = asked.pairs.len() - asked.disputed;
    let sure = if sure > 0 {
        format!(", {sure} re-raised match(es) asked about the record")
    } else {
        String::new()
    };
    let against = if violating > 0 {
        format!(", {violating} showing the code against the record")
    } else {
        String::new()
    };
    format!(
        "match judge: {} disputed pair(s) judged, {same} the same{sure}{against}",
        disputed.len()
    )
}

/// `p` without the candidates of finding `fi` past the judge's bound (`cut`): a pair the judge
/// did not see is not matched by the title rule either, and its finding stays raised.
fn uncut(fi: usize, p: &Plan, cut: &[(usize, usize)]) -> Plan {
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

/// The tool findings naming no rule that an asked pair the judge did not decide leaves raised,
/// each once; those past its bound the cut line names.
fn titleless(
    findings: &[Value],
    asked: &Asked,
    by_finding: &BTreeMap<usize, BTreeMap<usize, Verdict>>,
    matches: &[Option<Match>],
) -> Vec<usize> {
    let mut out: Vec<usize> = Vec::new();
    for &(fi, di) in asked.pairs.iter().take(asked.disputed) {
        let judged = by_finding.get(&fi).is_some_and(|m| m.contains_key(&di));
        let raised = matches.get(fi).is_none_or(Option::is_none);
        let plain = findings.get(fi).is_some_and(matching::names_no_rule);
        if plain && !judged && raised && !out.contains(&fi) {
            out.push(fi);
        }
    }
    out
}
