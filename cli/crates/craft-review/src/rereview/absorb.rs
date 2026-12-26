//! This round's verified findings reconciled with the prior round, as `reconcilePhase` in
//! `integrations/shared/review-reconcile-priors.mjs` does: one repeating a still-live prior is absorbed into it —
//! written onto its rationale, which the ledger carries and its next adjudicator is handed — and
//! one matching a tombstone is marked as a defect that came back. Only a judged finding (confirmed
//! or suspected) is absorbed: an unverified one may not hold a prior open. The CLI also keeps a
//! finding more severe than the prior it repeats as a finding of its own, so absorption never
//! lowers what the verdict counts.

use serde_json::Value;

use super::judge::field;
use super::{Chain, Fate, PriorFinding, clear};
use crate::absorbed;
use crate::dedup::sev_rank;
use crate::ledger;
use crate::report::Tier;

/// The field on a settled finding whose ledger row an unverified prior already holds, as
/// `ledgerDupOfUnverifiedPrior`.
pub(super) const LEDGER_DUP: &str = "ledgerDupOfUnverifiedPrior";

/// Whether `p` may host an absorbed finding, and in which order hosts are tried (still open before
/// regressed, as the engine's live priors are ordered). THE INVARIANT: a host gates the verdict in
/// this run at its own severity (`PriorFinding::gates`: still open or regressed, its tier checked) —
/// and so the next round adjudicates it, handed every site absorbed into it. Any other prior
/// (carried, retired, resolved, unverified, or open with an unverified tier) absorbs no judged
/// finding: one absorbed there would leave the report unjudged, so it stays a finding and counts by
/// its severity.
fn host_rank(p: &PriorFinding) -> Option<u8> {
    if !p.gates() {
        return None;
    }
    Some(u8::from(p.fate == Fate::Regressed))
}

/// Where a settled finding goes: absorbed into the prior at `index`, kept as more severe than it,
/// or kept with no prior to repeat.
enum Landing {
    Into(usize),
    Severer,
    /// An unverified finding at the site of an unverified prior: tracked on it, no second row.
    Tracked(usize),
    Own,
}

/// Unverified findings of this round that repeated an unverified prior in [`absorb_tracked`], so
/// [`super::clear_unverified`] keeps every unverified prior (including same-`(file, ruleId)` and
/// ruleless title-overlapping siblings) that any re-reported finding matches via
/// [`ledger::repeats`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tracked {
    findings: Vec<Value>,
}

impl Tracked {
    fn record(&mut self, finding: &Value) {
        self.findings.push(finding.clone());
    }

    pub(super) fn holds(&self, finding: &Value) -> bool {
        self.findings
            .iter()
            .any(|f| ledger::repeats(f, finding, false))
    }
}

/// Whether `host` (at its stored severity — never re-inflated by pre-verification floors) is at
/// least as strong as `finding` (after pre-verification floors) in stored severity, unraised and
/// per-claim/split-panel finalized severity across strict/non-strict and `panel_harm` outcomes
/// ([`crate::harm::raise::claims_cover`]), strict-mode maintainability blocking, test-strength-hold
/// immunity, test-gap regression reachability, verifier kind (metric vs tool vs code-skeptic), and
/// verification panel strength ([`crate::verify::panel_rank`]) at both full and light depths.
pub(super) fn route_covers(host: &Value, finding: &Value) -> bool {
    let f = crate::harm::apply_floors(finding);
    sev_rank(host) <= sev_rank(&f)
        && crate::harm::raise::claims_cover(host, &f)
        && (!crate::strict::is_maintainability(&f) || crate::strict::is_maintainability(host))
        && (!crate::harm::test_strength::exempt_from_hold(&f)
            || crate::harm::test_strength::exempt_from_hold(host))
        && (!crate::harm::is_weak(host) || crate::harm::is_weak(&f))
        && (!crate::harm::reach_is_regression(&f) || crate::harm::reach_is_regression(host))
        && crate::complexity::is_metric(host) == crate::complexity::is_metric(&f)
        && crate::tool::is_tool_finding(host) == crate::tool::is_tool_finding(&f)
        && crate::tool::is_tool_source(field(host, "source"))
            == crate::tool::is_tool_source(field(&f, "source"))
        && [false, true].into_iter().all(|light| {
            crate::verify::panel_rank(host, light) >= crate::verify::panel_rank(&f, light)
        })
}

/// Records `f` on `p`'s rationale, and by [`clear::OWN_REPEATS`], the number of sites it then
/// carries, that every finding recorded there so far is `p`'s own diagnostic reported again by its
/// tool, which the site's text alone does not say: one of the same tool and rule standing for nothing else, or, neither naming a rule,
/// under the same title, as [`crate::tool::distinct`] then holds of any `f` repeating `p`.
fn record(p: &mut PriorFinding, f: &Value) {
    let host = p.row.finding();
    let own = !clear::stands_for_more(&p.row)
        && !clear::stands_for_more(&ledger::LedgerRow::open(f))
        && crate::tool::is_tool_finding(f)
        && field(&host, "source") == field(f, "source")
        && crate::tool::rule_key(&host) == crate::tool::rule_key(f);
    p.row.why = absorbed::absorb_into(&p.row.why, f);
    if own {
        let count = clear::absorbed_count(&p.row.why);
        p.row
            .kept
            .insert(clear::OWN_REPEATS.into(), Value::from(count));
    } else {
        p.row.kept.remove(clear::OWN_REPEATS);
    }
}

/// Strips any stale `routedSkip` mark from an unverified ledger row's `kept` map when a re-found
/// unverified finding lacks `routedSkip: true` (e.g. its verifier failed or a full round stopped
/// before verifying it), so a later light rescan cannot mistake the row for a deliberately skipped
/// Low.
pub(super) fn sync_unverified_marks(kept: &mut serde_json::Map<String, Value>, finding: &Value) {
    if finding.get(crate::verify::ROUTED_SKIP) != Some(&Value::Bool(true)) {
        kept.remove(crate::verify::ROUTED_SKIP);
    }
}

/// The unverified prior an unverified finding repeats, as `markTrackedUnverified` collapses one
/// ("an unchecked site does not gain a row per round"): a judged host is never one, since it can
/// resolve and leave the ledger with the site. Nor is one its author set aside, whose word would
/// then hold a finding they never saw: the key is a file and a rule, which another defect shares.
/// Nor is one strictly less verifiable than `f` ([`route_covers`]), so a verifiable finding whose
/// verifier failed never collapses onto a plain-Low or light-skipped host. When multiple
/// unverified priors match, prefers an exact title match, then the one closest to `f`'s line
/// (ties broken by prior index).
fn tracker(chain: &Chain, f: &Value) -> Landing {
    let line = f.get("line").and_then(Value::as_i64);
    let title = field(f, "title");
    let host = chain
        .priors
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            let pf = p.row.finding();
            p.fate == Fate::Unverified
                && !p.row.author_set_aside()
                && route_covers(&pf, f)
                && ledger::repeats(f, &pf, p.located)
        })
        .min_by_key(|(i, p)| {
            let title_miss = u8::from(p.row.title != title);
            let dist = line.map_or(u64::MAX, |l| l.abs_diff(p.row.line));
            (title_miss, dist, *i)
        })
        .map(|(i, _)| i);
    host.map_or(Landing::Own, Landing::Tracked)
}

fn landing(chain: &Chain, hosts: &[usize], f: &Value) -> Landing {
    match Tier::of(f) {
        Tier::Confirmed | Tier::Suspected => {}
        Tier::Unverified => return tracker(chain, f),
        Tier::Refuted => return Landing::Own,
    }
    let host = hosts.iter().copied().find(|i| {
        chain
            .priors
            .get(*i)
            .is_some_and(|p| ledger::repeats(f, &p.row.finding(), p.located))
    });
    match host.and_then(|i| Some((i, chain.priors.get(i)?.row.finding()))) {
        Some((_, h)) if sev_rank(f) < sev_rank(&h) => Landing::Severer,
        Some((i, _)) => Landing::Into(i),
        None => Landing::Own,
    }
}

/// The settled findings reconciled with the prior round: a judged one repeating a still-live prior
/// leaves them and is recorded on the prior's rationale; a refuted one is left alone; one matching a
/// tombstone is marked REGRESSION. Returns the notes of what it did.
pub fn absorb(chain: &mut Chain, settled: &mut Vec<Value>) -> Vec<String> {
    absorb_tracked(chain, settled).0
}

/// [`absorb`], also returning [`Tracked`] so [`super::clear_unverified`] keeps every unverified
/// prior (and any matching sibling) that this round's unverified findings repeated.
pub fn absorb_tracked(chain: &mut Chain, settled: &mut Vec<Value>) -> (Vec<String>, Tracked) {
    let mut tracked_priors = Tracked::default();
    if chain.prior.is_none() {
        return (Vec::new(), tracked_priors);
    }
    let mut hosts: Vec<usize> = (0..chain.priors.len())
        .filter(|i| chain.priors.get(*i).and_then(host_rank).is_some())
        .collect();
    hosts.sort_by_key(|i| chain.priors.get(*i).and_then(host_rank));
    let (mut severer, mut tracked) = (0, 0);
    let mut kept = Vec::with_capacity(settled.len());
    for mut f in settled.drain(..) {
        match landing(chain, &hosts, &f) {
            Landing::Tracked(i) => {
                if let (Some(p), Some(obj)) = (chain.priors.get_mut(i), f.as_object_mut()) {
                    let raw = Value::Object(obj.clone());
                    record(p, &raw);
                    sync_unverified_marks(&mut p.row.kept, &raw);
                    tracked_priors.record(&raw);
                    obj.insert(LEDGER_DUP.into(), Value::Bool(true));
                    tracked += 1;
                }
                kept.push(f);
            }
            Landing::Into(i) => {
                if let Some(p) = chain.priors.get_mut(i) {
                    record(p, &f);
                    chain.absorbed += 1;
                }
            }
            Landing::Severer => {
                severer += 1;
                kept.push(f);
            }
            Landing::Own => kept.push(f),
        }
    }
    *settled = kept;
    let reraised = mark_regressions(chain, settled);
    let mut notes = notes(chain, severer, tracked);
    if reraised > 0 {
        notes.push(format!("re-review: {reraised} finding(s) match a defect the author dismissed in an earlier round, marked as re-raised (not a regression); each still counts by its severity"));
    }
    (notes, tracked_priors)
}

/// Extracts the leading round number token from a tombstone rationale (digits before `:` or
/// whitespace), returning `"?"` when absent.
fn tombstone_round(why: &str) -> &str {
    let Some(after) = why.split("round ").nth(1) else {
        return "?";
    };
    let digits = after.bytes().take_while(u8::is_ascii_digit).count();
    after.get(..digits).filter(|s| !s.is_empty()).unwrap_or("?")
}

/// Marks each reported finding that matches a tombstone, as `flagReturningDefects`: a `resolved` one
/// came back (a regression), a `dismissed` one is the author's dismissal raised again. Returns how
/// many were raised again.
fn mark_regressions(chain: &mut Chain, settled: &mut [Value]) -> usize {
    let mut reraised = 0;
    for f in settled.iter_mut().filter(|f| Tier::of(f) != Tier::Refuted) {
        let Some(t) = chain
            .tombstones
            .iter()
            .rev()
            .find(|t| ledger::returns_as(f, t))
        else {
            continue;
        };
        let round = tombstone_round(&t.why);
        let dismissed = t.why.starts_with("dismissed ");
        let why = if dismissed {
            format!(
                "{} NOTE: a defect the author dismissed in round {round} has been re-raised.",
                field(f, "why")
            )
        } else {
            format!(
                "{} REGRESSION: this exact defect was resolved in round {round} and has reappeared.",
                field(f, "why")
            )
        };
        if let Some(obj) = f.as_object_mut() {
            obj.insert("why".into(), Value::String(why));
            if dismissed {
                reraised += 1;
            } else {
                chain.regressions += 1;
            }
        }
    }
    reraised
}

fn notes(chain: &Chain, severer: usize, tracked: usize) -> Vec<String> {
    let mut notes = Vec::new();
    if tracked > 0 {
        notes.push(format!("re-review: {tracked} unverified finding(s) sit where an equally unverified prior finding already holds a ledger row: shown in this report, recorded on that prior, and not given a second row"));
    }
    if chain.absorbed > 0 {
        notes.push(format!("re-review: {} verified finding(s) repeated a prior finding still tracked at the same site, and were absorbed into it (recorded on its rationale, which the next round's adjudicator is handed) rather than reported twice", chain.absorbed));
    }
    if severer > 0 {
        notes.push(format!("re-review: {severer} finding(s) repeated a prior finding at its site but are more severe than it, so they are reported as findings of their own rather than absorbed"));
    }
    if chain.regressions > 0 {
        notes.push(format!("re-review: {} finding(s) match a defect an earlier round resolved, marked REGRESSION; each still counts by its severity", chain.regressions));
    }
    notes
}
