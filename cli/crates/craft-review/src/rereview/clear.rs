//! Retiring stale `Fate::Unverified` priors once their originating lens(es) re-read the file
//! cleanly over the whole branch without re-reporting them.
//!
//! A Low or Info finding routed past verification (`Route::Skip`) is never checked against the
//! code and therefore gets no adjudicator on later rounds. Without an exit transition, once its
//! file is fixed or re-read cleanly, it would stay `Carried unverified` forever until `--fresh` or
//! a memory record. When a clean whole-branch rescan (`ReScope::Rescan`, unnarrowed `since`) runs
//! every originating lens of such a prior cleanly over its file and the finding is not re-reported,
//! the prior becomes [`Fate::Cleared`]: dropped from the next round's ledger (neither carried
//! `open` nor written as a fake verified `closed` tombstone) and no longer printed as `Carried
//! unverified`.
//!
//! A deterministic gate tool's prior is retired on any re-review, delta or whole, once that tool
//! scanned its file cleanly to completion and reports the finding no more. A clippy run on one
//! package may report on another's file, so every run of the tool due in the round must have
//! finished clean, whatever package it was of ([`crate::gate::Track::unfinished`]). The tool judges
//! the one diagnostic the row names, so a row that also stands for another finding — merged into it
//! by the dedup, or absorbed into it by a later round — is never retired this way; its own
//! diagnostic absorbed again is no other finding.
//!
//! Runs inside `phases/memory.rs:settle` right after [`super::absorb_tracked`] and before memory
//! decisions/rules apply, so stale unverified priors are retired rather than wedged into
//! `Fate::SetAside`. If the run later turns `INCOMPLETE` or stops on a limit, [`restore_cleared`]
//! returns every `Fate::Cleared` prior to `Fate::Unverified`.

use serde_json::Value;

use super::{Chain, Fate, PriorFinding, Tracked};
use crate::absorbed;
use crate::anchor;
use crate::gate::ToolDiag;
use crate::ledger::LedgerRow;
use crate::profile::Profile;
use crate::prompts::ReScope;
use crate::read;
use crate::state::RunState;
use crate::tool;
use crate::verify::{self, Route};

/// Deterministic gate tools that record clean per-file scans (`ToolScan`) before line filtering.
const DETERMINISTIC_TOOLS: [&str; 5] =
    ["clippy", "clippy-pedantic", "semgrep", "statix", "deadnix"];

/// Whether `lens` ran cleanly and unnarrowed over `file` in `run`: at least one entry of `lens`
/// covers `file` (and its profile is known and actually reads `file` under `lens`, e.g. excluding
/// prose/data files for per-file `general` lenses), and every such entry completed with no hole
/// and no narrowed start (`since.is_empty()`).
fn lens_read_cleanly(run: &RunState, profiles: &[Profile], lens: &str, file: &str) -> bool {
    let mut entries = run
        .read
        .entries
        .iter()
        .filter(|e| {
            e.lens == lens
                && e.files.iter().any(|f| f.path == file)
                && profiles
                    .iter()
                    .find(|pr| pr.id == e.profile)
                    .is_some_and(|pr| pr.reads_file(&e.lens, file))
        })
        .peekable();
    entries.peek().is_some() && entries.all(|e| read::entry_complete(run, e) && e.since.is_empty())
}

/// Whether a raw `ToolDiag` matches a prior finding (matching `tool::distinct`: normalized `rule`
/// when both carry one, else normalized `title` with empty-title fail-closed).
fn diag_matches_prior(diag: &ToolDiag, prior_rule: &str, prior_title: &str) -> bool {
    if !prior_rule.is_empty() && !diag.rule.is_empty() {
        diag.rule == prior_rule
    } else {
        prior_title.is_empty() || diag.title.is_empty() || diag.title == prior_title
    }
}

/// Whether `tool_name` recorded at least one clean `ToolScan` covering `file` in `run.gate.tracks`,
/// left no due run unfinished, over whatever files, and none of its scans, over whatever files
/// too, reported a raw diagnostic matching `(prior_rule, prior_title)` on `file`.
fn tool_scanned_cleanly_without(
    run: &RunState,
    tool_name: &str,
    file: &str,
    prior_rule: &str,
    prior_title: &str,
) -> bool {
    let scans = || {
        run.gate
            .tracks
            .iter()
            .flat_map(|t| &t.tool_scans)
            .filter(|s| s.tool == tool_name)
    };
    let mut unfinished = run.gate.tracks.iter().flat_map(|t| &t.unfinished);
    !unfinished.any(|t| t == tool_name)
        && scans().any(|s| s.files.iter().any(|f| f == file))
        && !scans()
            .flat_map(|s| &s.findings)
            .any(|d| d.file == file && diag_matches_prior(d, prior_rule, prior_title))
}

/// Whether `p` in `run.chain` is a stale unverified LLM-lens prior that may be cleared on a
/// whole-branch rescan (`ReScope::Rescan`).
fn clearable_by_lens(
    run: &RunState,
    p: &PriorFinding,
    profiles: &[Profile],
    tracked: &Tracked,
    prior_incomplete: bool,
) -> bool {
    if p.fate != Fate::Unverified || p.row.author_set_aside() {
        return false;
    }
    let finding = p.row.finding();
    let floored = crate::harm::apply_floors(&finding);
    // Plain Lows/Infos (`route_in(..., false) == Route::Skip` after pre-verification severity
    // floors) retire cleanly on any whole-branch rescan once not re-reported. Full-depth
    // verifiable Lows (`SAF-001`..`ERR-002`, failure-path must-fix Lows, complexity-metric Lows)
    // are protected after an incomplete prior round (`prior_incomplete`); after a finished prior
    // round they retire on a clean full rescan (`!run.light`), and on a light rescan only when
    // stamped `routedSkip: true` (deliberately skipped by a light round rather than left unjudged
    // by an incomplete full round).
    let routed_skip = finding.get(verify::ROUTED_SKIP) == Some(&Value::Bool(true));
    let route_light = !prior_incomplete && (!run.light || routed_skip);
    if tracked.holds(&finding)
        || tool::is_tool_finding(&finding)
        || verify::route_in(&floored, route_light) != Route::Skip
    {
        return false;
    }
    let Some(file) = anchor::within(&p.row.file, run.context.top()) else {
        return false;
    };
    let lenses = verify::lenses(&finding);
    !lenses.is_empty()
        && lenses
            .iter()
            .all(|lens| lens_read_cleanly(run, profiles, lens, &file))
}

/// The field of a ledger row all of whose absorbed sites are its own diagnostic reported again by
/// its tool; without it a site may be anything, one under the row's own title too.
pub(super) const OWN_REPEATS: &str = "ownRepeats";

/// Whether `row` stands for more findings than its own `(toolRule, title)` names: duplicates
/// `dedup::merge` folded into it, of which it keeps the winning member's, or findings of a later
/// round [`super::absorb_tracked`] absorbed into it, kept only as a `file:line: title` in its
/// `why`, the ones past the first few as a count — unless each of them was its own diagnostic
/// ([`OWN_REPEATS`]).
pub(super) fn stands_for_more(row: &LedgerRow) -> bool {
    let (sites, more) = absorbed::sites(&row.why);
    let absorbed = !sites.is_empty() || more > 0;
    row.sources.is_some()
        || row.why.contains(crate::dedup::MERGED_BY)
        || (absorbed && row.kept.get(OWN_REPEATS) != Some(&Value::Bool(true)))
}

/// Whether `p` in `run.chain` is a `Fate::Unverified` prior of one deterministic gate tool,
/// standing for its own finding alone ([`stands_for_more`]), whose tool scanned `file` cleanly to
/// completion, with no due run of it unfinished, without reporting a matching raw diagnostic (valid
/// on both `ReScope::Fixes` and `ReScope::Rescan`).
fn clearable_by_tool(run: &RunState, p: &PriorFinding, tracked: &Tracked) -> bool {
    if p.fate != Fate::Unverified || p.row.author_set_aside() || stands_for_more(&p.row) {
        return false;
    }
    let finding = p.row.finding();
    if tracked.holds(&finding) {
        return false;
    }
    let sources = tool::finding_lenses(&finding);
    let [tool_name] = sources.as_slice() else {
        return false;
    };
    if !DETERMINISTIC_TOOLS.contains(&tool_name.as_str()) {
        return false;
    }
    let Some(file) = anchor::within(&p.row.file, run.context.top()) else {
        return false;
    };
    let prior_rule = tool::rule_key(&finding);
    let prior_title = tool::title_key(&finding);
    if prior_rule.is_empty() && prior_title.is_empty() {
        return false;
    }
    let clean =
        |tool: &str| tool_scanned_cleanly_without(run, tool, &file, &prior_rule, &prior_title);
    // Where both clippy passes report one lint at one line the gate keeps the first one's seed, so
    // a `clippy` row may stand for the pedantic pass's report too.
    clean(tool_name) && (tool_name != "clippy" || clean("clippy-pedantic"))
}

/// Retires each stale `Fate::Unverified` prior of `run`:
/// - LLM-lens priors: strictly on a whole-branch rescan (`ReScope::Rescan`) when every originating
///   lens ran cleanly and unnarrowed over its file without re-reporting it.
/// - Pure single-tool deterministic gate priors: on both `ReScope::Fixes` and `ReScope::Rescan`
///   when the originating deterministic gate tool scanned its file cleanly to completion, left no
///   due run unfinished and reported no matching raw diagnostic (captured before line filtering).
///   A row another finding was merged or absorbed into stays: its own diagnostic gone says nothing
///   of the other's.
///
/// Does nothing when required work failed (`!run.not_run.is_empty()`) or when started below the
/// repository's top (`!run.context.top.is_empty()`), since a prior row's relative path may name
/// another file than the repo-root path `run.read` and `run.gate` record.
pub fn clear_unverified(run: &mut RunState, profiles: &[Profile], tracked: &Tracked) {
    let Some(prior) = &run.chain.prior else {
        return;
    };
    if !matches!(run.context.re_review, ReScope::Fixes | ReScope::Rescan)
        || run.chain.unchanged.is_some()
        || run.exit.is_some()
        || !run.not_run.is_empty()
        || !run.context.top.is_empty()
    {
        return;
    }
    let prior_incomplete = prior.incomplete;
    let rescan = run.context.re_review == ReScope::Rescan;
    let to_clear: Vec<usize> = run
        .chain
        .priors
        .iter()
        .enumerate()
        .filter(|(_, p)| {
            (rescan && clearable_by_lens(run, p, profiles, tracked, prior_incomplete))
                || clearable_by_tool(run, p, tracked)
        })
        .map(|(i, _)| i)
        .collect();
    for i in to_clear {
        if let Some(p) = run.chain.priors.get_mut(i) {
            p.fate = Fate::Cleared;
        }
    }
}

/// Restores every `Fate::Cleared` prior back to `Fate::Unverified` (used when a run stops or ends
/// `INCOMPLETE` after `clear_unverified` ran).
pub fn restore_cleared(chain: &mut Chain) {
    for p in &mut chain.priors {
        if p.fate == Fate::Cleared {
            p.fate = Fate::Unverified;
        }
    }
}

#[cfg(test)]
mod tests;
