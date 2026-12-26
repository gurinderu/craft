//! What a finished run says: the run's verdict from its settled findings, and the Markdown report.

use craft_kernel::verdict::{
    BaseVerdict, FindingVerdict, Severity as KernelSeverity, Tier as KernelTier, VerdictCaps,
    compute_verdict, findings_base_verdict,
};
use craft_store::js::JsStr;
use serde_json::Value;

use crate::coverage;
use crate::state::{RunState, Track};

mod consumer_lines;
mod delta;
mod dropped;
mod gap_cap;
#[cfg(test)]
mod gap_cap_tests;
mod gate_cap;
#[cfg(test)]
mod gate_cap_tests;
mod light;
#[cfg(test)]
mod plain_tests;
mod reduced_cap;
#[cfg(test)]
mod reduced_cap_tests;
#[cfg(test)]
mod repo_bytes_tests;
mod rereview;
#[cfg(test)]
mod seam_tests;
#[cfg(test)]
mod tests;
pub mod unverified;

use rereview::rereview_line;

pub use crate::settle::Tier;

/// How many findings are confirmed, suspected, refuted and unverified, in that order.
#[must_use]
pub fn tier_counts(state: &RunState) -> [usize; 4] {
    let mut n = [0_usize; 4];
    for f in &state.settled {
        let slot = match Tier::of(f) {
            Tier::Confirmed => 0,
            Tier::Suspected => 1,
            Tier::Refuted => 2,
            Tier::Unverified => 3,
        };
        if let Some(c) = n.get_mut(slot) {
            *c += 1;
        }
    }
    n
}

/// The run's verdict: a coverage exit's own; else Block on a confirmed Critical or High, Warning on
/// a confirmed Medium or an asked gate that stayed unknown (`gate_cap`), Approve otherwise — and,
/// when something the review needed did not run (`not_run`, where every finding verification
/// failed to judge is named), INCOMPLETE in place of Approve and a red or capped verdict marked
/// ` (INCOMPLETE)`, as `honestVerdict`; otherwise, when changed
/// files that carry code went unreviewed (`coverage::gap`), marked ` (PARTIAL COVERAGE)`, as
/// `verdictSuffix` in `integrations/shared/review-coverage.mjs`: a hole a re-run will not fill.
#[must_use]
pub fn verdict(state: &RunState) -> String {
    let items = verdict_projections(state);
    let base = findings_base_verdict(&items, state.context.strict);
    let partial_coverage = !coverage::gap(&state.uncovered).is_empty();
    let stands =
        |e: &&coverage::Exit| base == BaseVerdict::Approve && !reduced_cap::over_exit(state, e);
    if let Some(exit) = state.exit.as_ref().filter(stands) {
        if exit.verdict.contains("INCOMPLETE") || !partial_coverage {
            return exit.verdict.clone();
        }
        return format!("{} (PARTIAL COVERAGE)", exit.verdict);
    }
    let caps = VerdictCaps {
        strict: state.context.strict,
        gate_cap: !crate::gate::unknown::profiles(&state.gate).is_empty(),
        gap_cap: !state.capped.is_empty(),
        reduced: reduced_cap::is_reduced(state),
        incomplete: !state.not_run.is_empty(),
        partial_coverage,
    };
    compute_verdict(&items, caps).as_str().to_owned()
}

/// Whether a run of the verdict `verdict` ends INCOMPLETE: its ledger closes nothing and counts no
/// round. A red gate's run does not, whatever did not run after it.
pub(crate) fn incomplete(state: &RunState, verdict: &str) -> bool {
    state.gate.exit().is_none() && verdict.contains("INCOMPLETE")
}

/// The verdict line as the report and the finished step show it: a coverage exit's own line, else
/// the verdict with what a coverage gap left out; marked as a light pass's when it was one.
#[must_use]
pub fn verdict_line(state: &RunState, verdict: &str) -> String {
    let gap = coverage::gap(&state.uncovered);
    // A reduced round says why it does not approve (never over the gate's cap or INCOMPLETE).
    let reduced = reduced_cap::reason(state, gate_cap::cap(state, findings_verdict(state)));
    let line = match (&state.exit, gap.is_empty()) {
        (Some(exit), _) if exit.verdict == verdict => exit.line.clone(),
        (Some(exit), _) if reduced.is_some() => {
            let what = exit
                .line
                .split_once(" — ")
                .map_or(exit.line.as_str(), |(_, m)| m);
            format!("{verdict} — {what}")
        }
        (Some(_), _) => format!("{verdict} — {}", rereview_line(state)),
        (None, true) => verdict.to_owned(),
        (None, false) => format!(
            "{verdict} — {}: this verdict covers only the files its language profiles reviewed",
            coverage::note(&gap)
        ),
    };
    // An unknown gate says why it holds the verdict (realm @nick/craft, node #487).
    let line = match gate_cap::reason(state) {
        Some(why) if line == verdict => format!("{line} — {why}"),
        Some(why) => format!("{line} · {why}"),
        None => line,
    };
    // A coverage gap says why it holds an otherwise clean verdict, once: a held exit's own line
    // names its gaps already (`coverage::held`).
    let held = state
        .exit
        .as_ref()
        .is_some_and(|e| e.verdict == verdict && e.verdict == coverage::NOTHING_TO_REVIEW_HELD);
    let gap_why = gap_cap::reason(state, gate_cap::cap(state, findings_verdict(state)));
    let line = match gap_why.filter(|_| !held) {
        Some(why) if line == verdict => format!("{line} — {why}"),
        Some(why) => format!("{line} · {why}"),
        None => line,
    };
    let line = match reduced {
        Some(why) if line == verdict => format!("{line} — {why}"),
        Some(why) => format!("{line} · {why}"),
        None => line,
    };
    let line = if strict_escalates(state) {
        format!(
            "{line} · strict maintainability mode escalated it: a confirmed maintainability finding at Medium or above is a presumptive blocker"
        )
    } else {
        line
    };
    // A round that ran no lens because nothing changed is no light pass of anything.
    if state.light && state.chain.unchanged.is_none() {
        light::mark(&line, state.chain.lightened)
    } else {
        line
    }
}

/// The verdict the findings alone give: Block on a Critical or High (or strict mode's bar),
/// Warning on a Medium, Approve otherwise.
fn findings_verdict(state: &RunState) -> &'static str {
    let items = verdict_projections(state);
    findings_base_verdict(&items, state.context.strict).as_str()
}

/// Projects the findings that hold the verdict onto [`FindingVerdict`] for `craft_kernel::verdict`.
fn verdict_projections(state: &RunState) -> Vec<FindingVerdict> {
    verdict_findings(state)
        .iter()
        .map(|f| {
            let raw = field(f, "severity");
            let severity = KernelSeverity::parse_ascii_ci(raw).unwrap_or(KernelSeverity::Info);
            let maintainability =
                crate::strict::is_maintainability(f) && KernelSeverity::parse(raw).is_some();
            FindingVerdict {
                tier: KernelTier::Confirmed,
                severity,
                maintainability,
            }
        })
        .collect()
}

/// The findings that hold the verdict: the confirmed ones and the prior round's still open.
fn verdict_findings(state: &RunState) -> Vec<Value> {
    let confirmed = state
        .settled
        .iter()
        .filter(|f| Tier::of(f) == Tier::Confirmed)
        .cloned();
    confirmed.chain(state.chain.gating()).collect()
}

/// Whether strict mode's maintainability bar makes the verdict Block.
fn strict_escalates(state: &RunState) -> bool {
    crate::strict::blocks(state.context.strict, verdict_findings(state).iter())
}

fn field<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

/// What an agent wrote, as the report renders it: one line, its escapes and control characters
/// dropped ([`crate::plain::plain`]), so none reaches the terminal that shows the report.
fn one_line(s: &str) -> String {
    crate::plain::plain(s)
}

/// A path or a ref the reviewed repository chose, as the report shows it: every control spelled,
/// nothing dropped ([`crate::plain::visible`], realm @nick/craft, node #884).
fn shown(s: &str) -> String {
    crate::plain::visible(s)
}

/// One finding as a report entry.
fn entry(f: &Value) -> String {
    let line = f.get("line").and_then(Value::as_i64).unwrap_or(0);
    let by = match f.get("sources").and_then(Value::as_array) {
        Some(s) => s
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", "),
        None => field(f, "source").to_owned(),
    };
    let corrected = crate::anchor::moved_from(f)
        .map_or_default(|from| format!(" (line corrected from {from})"));
    let mut e = format!(
        "- **{}** `{}:{line}`{corrected} — {} ({})\n  - Why: {}\n",
        one_line(field(f, "severity")),
        shown(field(f, "file")),
        one_line(field(f, "title")),
        one_line(&by),
        one_line(field(f, "why")),
    );
    if let Some(v) = Some(field(f, "verifierReason")).filter(|r| !r.is_empty()) {
        e.push_str(&format!("  - Verifier: {}\n", one_line(v)));
    }
    e
}

/// The header lines: what was reviewed, each profile's plan and the lens rounds.
fn header(state: &RunState) -> String {
    let d = &state.diff;
    let short = |sha: &str| sha.get(..12).unwrap_or(sha).to_owned();
    let tree = if d.dirty {
        ", with uncommitted changes"
    } else {
        ", clean tree"
    };
    let taken: Vec<String> = state
        .tracks
        .iter()
        .map(|t| format!("{} {}", t.files.len(), lang(&t.profile)))
        .collect();
    let scope = state
        .context
        .scope
        .as_deref()
        .map_or_else(String::new, |s| format!(" under `{}`", shown(s)));
    let mut out = format!(
        "Head `{}`{tree}; base `{}` (merge-base `{}`), {} changed file(s){scope}{}.\n\n",
        shown(&d.head),
        shown(&d.base),
        short(&d.merge_base),
        d.files.len(),
        if taken.is_empty() {
            String::new()
        } else {
            format!(", {}", taken.join(", "))
        }
    );
    out.push_str(&delta::paragraph(d));
    for t in &state.tracks {
        plan_lines(state, t, &mut out);
    }
    if state.tracks.iter().all(|t| t.plan.is_none()) {
        return out;
    }
    for y in &state.rounds.yields {
        out.push_str(&format!(
            "- Round {}: {} lens(es) dispatched, {} returned, {} new finding(s).\n",
            y.round, y.agents, y.returned, y.new_findings
        ));
    }
    out.push('\n');
    out
}

/// What a report calls a profile's files: its language.
fn lang(profile: &str) -> String {
    crate::profile::Profile::load(profile).map_or_else(|_| profile.to_owned(), |p| p.lang)
}

/// One track's plan: its size, depth, rounds, the lenses planned and those that ran, and what the
/// scout's surfaces dropped; named by its profile when the run has more than one.
fn plan_lines(state: &RunState, t: &Track, out: &mut String) {
    let Some(plan) = &t.plan else {
        return;
    };
    let depth = if state.light {
        "light pass"
    } else {
        "full review"
    };
    let whose = if state.tracks.len() > 1 {
        format!(" ({})", t.profile)
    } else {
        String::new()
    };
    let ran = state.rounds.ran(&t.profile, plan);
    out.push_str(&format!(
        "Plan{whose}: {} diff, {depth}, at most {} round(s). Lenses planned: {}; ran: {}.\n",
        plan.size_bucket,
        plan.max_rounds,
        plan.lenses.join(", "),
        if ran.is_empty() {
            "none".into()
        } else {
            ran.join(", ")
        },
    ));
    out.push_str(&crate::narrow::lines(
        &state.rounds.narrow,
        &t.profile,
        &whose,
    ));
    if !plan.metrics_dropped.is_empty() {
        out.push_str(&format!(
            "Dropped for want of the code graph's numbers{whose} (the note or the coverage gap says why): {}.\n",
            plan.metrics_dropped.join(", ")
        ));
    }
    if !plan.surface_dropped.is_empty() {
        out.push_str(&format!(
            "Dropped by the scout's surfaces{whose}: {}.\n",
            plan.surface_dropped.join(", ")
        ));
    }
    let prose = t.files.iter().any(|f| coverage::is_prose(f));
    held_back(plan, (&whose, prose), out);
}

/// What the plan held back and why (realm @nick/craft, nodes #625, #934): the signal-gated lenses
/// whose signal the diff did not show, the per-file lenses of a part of nothing but data (and
/// prose, when the part holds some), and the data files (and prose) a part with source kept from
/// its per-file lenses.
fn held_back(plan: &crate::plan::Plan, (whose, prose): (&str, bool), out: &mut String) {
    let (only, kept) = if prose {
        (
            "Held back, the part is prose and data only (read by the whole-diff lenses and security)",
            "Kept from the per-file lenses (prose and data, read by the whole-diff lenses and security)",
        )
    } else {
        (
            "Held back, the part is data only (read by the whole-diff lenses and security)",
            "Kept from the per-file lenses (data, read by the whole-diff lenses and security)",
        )
    };
    let lines = [
        (&plan.signal_skipped, "Held back, no diff signal for them"),
        (&plan.profile_off, "Turned off by the reviewer's profile"),
        (&plan.data_skipped, only),
        (&plan.data_files, kept),
    ];
    for (names, why) in lines.into_iter().filter(|(n, _)| !n.is_empty()) {
        // The data and prose files are the repository's paths; a lens name reads the same spelled.
        let names: Vec<String> = names.iter().map(|n| shown(n)).collect();
        out.push_str(&format!("{why}{whose}: {}.\n", names.join(", ")));
    }
    // What the plan would have run that the reviewer's allowed list cut (realm @nick/craft, node
    // #844), or would have cut but for `--all-lenses`.
    if let Some(a) = plan.allowed.as_ref().filter(|a| !a.cut.is_empty()) {
        let why = if a.widened {
            "Run by `--all-lenses`, though the reviewer's allowed list would cut them"
        } else {
            "Cut by the reviewer's allowed list"
        };
        out.push_str(&format!("{why}{whose}: {}.\n", a.cut.join(", ")));
    }
}

/// The findings the verdict stands on: the priors going against memory and every settled finding
/// not refuted.
fn in_verdict(state: &RunState) -> Vec<Value> {
    state
        .chain
        .contradicting()
        .into_iter()
        .chain(
            state
                .settled
                .iter()
                .filter(|f| Tier::of(f) != Tier::Refuted)
                .cloned(),
        )
        .collect()
}

/// The report's memory part, as the report renders it and plain ([`crate::plain::block`]): what
/// memory set aside, the rules covered and the findings
/// going against a record, the `## Memory` line followed by what the decisions and the rules did
/// (the `prior decisions:` and `project rules:` notes the report lists under Notes — how many were
/// given, set aside and raised again), what was refused, and the tools' finding titles — their
/// words kept, their escapes dropped, a title holding control characters an edge no record is
/// matched by. The finished step carries it (`memorySections`), so a parent engine that reads only
/// the step's answer lifts each of its sections by heading, whichever driver prints it (realm
/// @nick/craft, node #196).
#[must_use]
pub fn memory_sections(state: &RunState) -> String {
    let in_verdict = in_verdict(state);
    let applied: Vec<&str> = state
        .notes
        .iter()
        .map(String::as_str)
        .filter(|n| n.starts_with("prior decisions: ") || n.starts_with("project rules: "))
        .collect();
    let memory = state
        .memory
        .report_noting(&state.chain.deferred(), &in_verdict, &applied);
    let titles = crate::plain::block(&crate::tool::titles_section(&in_verdict));
    format!("{memory}{titles}")
}

/// Writes the report of the run in `dir`, and beside it the findings it holds apart
/// ([`unverified`]).
///
/// # Errors
/// When a file cannot be written.
pub(crate) fn write(
    dir: &std::path::Path,
    state: &RunState,
    verdict: &str,
) -> Result<(), crate::step::StepError> {
    // The file first: a report never names one its write did not leave.
    unverified::write(dir, state)?;
    let path = crate::state::report_path(dir);
    // The backstop of every section: what an agent, a host or a tool wrote never reaches the file
    // as an escape, whichever section renders it. The tool finding titles, kept verbatim for
    // memory to match, lose theirs too — a title holding control characters is an edge no
    // record is matched by.
    std::fs::write(&path, crate::plain::block(&markdown(state, verdict)))
        .map_err(|source| crate::step::StepError::NoReport { path, source })
}

/// The Markdown report of a finished run: the verdict, then the findings grouped by tier, worst
/// first in each.
#[must_use]
pub fn markdown(state: &RunState, verdict: &str) -> String {
    let mut out = format!(
        "# craft review\n\n## Verdict\n\n{}\n\n{}",
        one_line(&verdict_line(state, verdict)),
        header(state)
    );
    out.push_str(&rereview::section(state));
    match state.exit.as_ref() {
        Some(exit) => listed(exit.listed.as_deref(), &state.diff.files, &mut out),
        None => listed(Some(NOT_COVERED), &unread(state), &mut out),
    }
    degraded(state, &mut out);
    out.push_str(&crate::gate::section(&state.gate));
    if state.exit.is_none() {
        findings(state, &mut out);
    }
    let in_verdict = in_verdict(state);
    out.push_str(&state.memory.report(&state.chain.deferred(), &in_verdict));
    out.push_str(&crate::publish::section(state));
    out.push_str(&crate::tool::titles_section(&in_verdict));
    out.push_str(&crate::sources::section(
        &state.context.sources,
        &state.settled,
    ));
    out.push_str(&crate::consumers::section(&state.context.consumers));
    for (line, _) in consumer_lines::all(state) {
        out.push_str(&line);
    }
    out.push_str(&crate::critic::section(state));
    out.push_str(&crate::units::section(&state.units));
    out.push_str(&crate::read::shadow::section(&state.read.shadow));
    out.push_str("\n## Not run\n\n");
    for n in &not_run(state) {
        out.push_str(&format!("- {}\n", one_line(n)));
    }
    out.push_str(&format!("- {}\n", light::cli_not_run(state)));
    if !state.notes.is_empty() {
        out.push_str("\n## Notes\n\n");
        for n in &state.notes {
            out.push_str(&format!("- {}\n", one_line(n)));
        }
    }
    if state.light && state.chain.unchanged.is_none() {
        out.push_str(&light::section(state));
    }
    out.push_str(&crate::extra::section(state));
    out
}

/// The heading of the changed files a run that reviewed code left out.
const NOT_COVERED: &str = "Not reviewed (no lens read them)";

/// The changed files no lens read, in diff order (realm @nick/craft, node #934): those no profile
/// took, and those of a part no lens of whose plan reads them — a part the reviewer's allowed list
/// left with no lens among them.
fn unread(state: &RunState) -> Vec<String> {
    let read = |f: &str| {
        state.tracks.iter().any(|t| {
            let reads = |plan: &crate::plan::Plan| {
                crate::profile::Profile::load(&t.profile).is_ok_and(|p| plan.reads(&p, f))
            };
            t.files.iter().any(|x| x == f) && t.plan.as_ref().is_none_or(reads)
        })
    };
    coverage::unread(&state.diff.files, read)
}

/// The changed files under `heading`, when there is one and a file to list.
fn listed(heading: Option<&str>, files: &[String], out: &mut String) {
    let Some(heading) = heading.filter(|_| !files.is_empty()) else {
        return;
    };
    out.push_str(&format!("## {heading}\n\n"));
    for f in files {
        out.push_str(&format!("- {}\n", shown(f)));
    }
    out.push('\n');
}

/// What did not run, each coverage gap named beside it as one: the report's "Not run".
#[must_use]
pub fn not_run(state: &RunState) -> Vec<String> {
    let mut all = state.not_run.clone();
    all.extend(capped(state));
    all
}

/// Each coverage gap, marked as one: the finished step's and the status's `capped`, and so the
/// run's record — apart from `notRun`, which holds only what the review needed, so no reader
/// takes a gap for an INCOMPLETE run (realm @nick/craft, node #541).
#[must_use]
pub fn capped(state: &RunState) -> Vec<String> {
    gap_cap::named(state)
}

/// How the run was weaker than asked.
///
/// The host's notes, the rubric skills no path was found for, a recall that may not have read the
/// store (its query failed, its agent died or gave no list or could not reach the pinned backend,
/// its answer was truncated, or the launcher's recall was so), the gate's
/// unread changed lines, a mutants run that fell short of what it was to run, then the CONSUMERS lines no lens marked per line and no seam pass read (realm @nick/craft, node #531).
#[must_use]
pub fn degraded_notes(state: &RunState) -> Vec<String> {
    let mut notes = state.degraded.clone();
    notes.extend(skills_note(state));
    notes.extend(state.memory.source.degraded_notes());
    notes.extend(state.gate.unread_note());
    notes.extend(state.gate.mutants.degraded_note());
    notes.extend(
        consumer_lines::all(state)
            .into_iter()
            .filter(|(_, degraded)| *degraded)
            .map(|(line, _)| line.trim_start_matches("- ").js_trim_end().to_owned()),
    );
    notes
}

/// The rubric skills the tasks were told to load that no absolute path was found for: an agent
/// without a Skill tool may have judged without them, which the report says rather than reading clean.
fn skills_note(state: &RunState) -> Option<String> {
    let mut names = state.skills_unresolved.clone();
    for name in crate::prompts::skills::unresolved(&state.context, &state.tasks) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    (!names.is_empty()).then(|| {
        format!(
            "the skill(s) {} the tasks were told to load could not be named by an absolute path (craft's plugin root is unknown to this run, or holds no such skill): a task agent without a Skill tool may have judged without its rubric.",
            names.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")
        )
    })
}

/// How the run was weaker than asked, as its host said: before the findings, so they are read with it.
fn degraded(state: &RunState, out: &mut String) {
    let skills = skills_note(state);
    let memory = state.memory.source.degraded_notes();
    let mutants = state.gate.mutants.degraded_note();
    if state.degraded.is_empty() && skills.is_none() && memory.is_empty() && mutants.is_none() {
        return;
    }
    out.push_str("## Degraded\n\nThe host ran part of this review weaker than it asked:\n\n");
    for d in state
        .degraded
        .iter()
        .chain(skills.iter())
        .chain(memory.iter())
        .chain(mutants.iter())
    {
        out.push_str(&format!("- {}\n", one_line(d)));
    }
    out.push('\n');
}

/// The findings by tier and their count.
fn findings(state: &RunState, out: &mut String) {
    let tiers = [
        (Tier::Confirmed, "Confirmed"),
        (Tier::Suspected, "Suspected"),
        (Tier::Unverified, "Unverified"),
        (Tier::Refuted, "Refuted"),
    ];
    for (want, name) in tiers {
        let mut list: Vec<(usize, String)> = state
            .settled
            .iter()
            .filter(|f| Tier::of(f) == want && !unverified::held(f))
            .map(|f| (crate::dedup::sev_rank(f), entry(f)))
            .collect();
        list.sort_by_key(|(rank, _)| *rank);
        out.push_str(&format!("## {name} findings\n\n"));
        let apart = if want == Tier::Unverified {
            unverified::line(state)
        } else {
            String::new()
        };
        if list.is_empty() && apart.is_empty() {
            out.push_str("None.\n");
        }
        for (_, e) in list {
            out.push_str(&e);
        }
        out.push_str(&apart);
        out.push('\n');
    }
    let [c, s, r, u] = tier_counts(state);
    out.push_str(&format!(
        "{} finding(s) reported: {c} confirmed, {s} suspected, {r} refuted, {u} unverified.\n",
        state.settled.len()
    ));
}
