//! The audit's report as Markdown: the `## Verdict` block first, what was read, the mechanical
//! gate as the review's report states it, then the findings that stand, worst first.

use std::path::Path;

use craft_review::settle::Tier;
use serde_json::Value;

use super::entry::{capped, field};
use super::{Summary, UNREAD, UNVERIFIED};
use crate::state::AuditState;

fn rank(f: &Value) -> usize {
    ["Critical", "High", "Medium", "Low", "Info"]
        .iter()
        .position(|s| *s == field(f, "severity"))
        .unwrap_or(9)
}

/// The entries of the findings of `tier` worth listing, worst first, under `title`; "" for none.
fn section(sum: &Summary, title: &str, tier: Tier) -> String {
    let mut list: Vec<&Value> = sum
        .listed()
        .into_iter()
        .filter(|f| Tier::of(f) == tier)
        .collect();
    if list.is_empty() {
        return String::new();
    }
    list.sort_by_key(|f| rank(f));
    let body: String = list.into_iter().map(capped).collect();
    format!("\n## {title}\n\n{body}")
}

/// What a red gate left unread: every file, by no lens; and each lens it kept from running.
fn not_run(s: &AuditState, sum: &Summary) -> String {
    let mut out = format!(
        "- Files: none of {} read, of {} tracked: no lens ran, as the mechanical gate is red (see Gate below). Fix it and start a new audit; a resume runs no lens over a red gate.\n",
        s.scout.audited(),
        s.scout.tracked,
    );
    for (profile, lenses) in &sum.gate.not_run {
        out.push_str(&format!(
            "- Lenses of {profile} NOT RUN (gate red): {}.\n",
            lenses.join(", ")
        ));
    }
    out
}

/// What the audit read and what it did not, one line each.
fn coverage(dir: &Path, s: &AuditState, sum: &Summary) -> String {
    if sum.gate.red() {
        return not_run(s, sum);
    }
    let audited = s.scout.audited();
    let mut out = format!(
        "- Files: {} of {audited} read, of {} tracked; {} outside every profile (project configuration, prose, images).\n",
        audited - sum.not_read().min(audited),
        s.scout.tracked,
        s.scout.outside.len(),
    );
    if !crate::prompts::root::known(s) {
        out.push_str(&format!("- {}\n", crate::prompts::root::UNROOTED));
    }
    if !sum.unread.is_empty() {
        out.push_str(&format!(
            "- Unread: {} file(s), listed in `{UNREAD}` beside this report — a lens agent the budget did not buy, or one that gave no answer. Resume the run to read them: `{}`.\n",
            sum.unread.len(),
            s.args.resume(dir),
        ));
    }
    if !sum.unjudged.is_empty() {
        out.push_str(&format!(
            "- Unjudged: {} finding(s) at Medium or above whose verifier gave no verdict; a resume hands them to a new one: `{}`.\n",
            sum.unjudged.len(),
            s.args.resume(dir),
        ));
    }
    out.push_str(&super::gone::lines(&sum.gone));
    out.push_str(&format!(
        "- Lens agents: {} of {} answered, in {} pass(es).\n",
        sum.answered, sum.jobs, s.pass
    ));
    let [c, su, r, u] = sum.tiers();
    out.push_str(&format!(
        "- Findings: {c} confirmed, {su} suspected, {r} refuted, {u} unverified.\n"
    ));
    let held = sum.held().len();
    if held > 0 {
        out.push_str(&format!(
            "- {held} Low or Info finding(s) no verifier checked are not listed here: they are in `{UNVERIFIED}` beside this report.\n"
        ));
    }
    for (profile, left) in sum.left.iter().filter(|(_, l)| !l.is_empty()) {
        out.push_str(&format!(
            "- Lenses of {profile} an audit does not run: {}.\n",
            left.join(", ")
        ));
    }
    out
}

/// What each dimension came to, one line each, and which work a resume retries; "" for
/// a run with none.
fn dimensions(dir: &Path, s: &AuditState, sum: &Summary) -> String {
    if sum.dimensions.is_empty() {
        return String::new();
    }
    let mut out = String::from("\n## Dimensions\n\n");
    for d in &sum.dimensions {
        out.push_str(&format!("- {}\n", d.line()));
    }
    if sum.dimension_warning() {
        out.push_str("\nA dimension NOT RUN keeps this audit from approving: an Approve is held at Warning. Unavailable tools need a new run after the environment changes.\n");
    }
    if sum.dimension_open() {
        out.push_str(&format!(
            "\nResume the run to retry interrupted work or missing evidence: `{}`.\n",
            s.args.resume(dir)
        ));
    }
    out
}

/// The report of the audit `s` in `dir` as `sum` says it, `lost` the writes that did not land and
/// `refile` whether its record is one of them, which a resume files again.
#[must_use]
pub fn markdown(
    dir: &Path,
    s: &AuditState,
    sum: &Summary,
    lost: &[String],
    refile: bool,
) -> String {
    let mut out = String::from("# craft audit\n\n");
    for l in lost {
        out.push_str(&format!("> **Not filed**: {l}"));
        if refile {
            out.push_str(&format!(
                "; a resume files a record — this pass's, or its own when a new pass reads what is left: `{}`",
                s.args.resume(dir)
            ));
        }
        out.push('\n');
    }
    if !lost.is_empty() {
        out.push('\n');
    }
    out.push_str(&format!("## Verdict\n\n**{}**\n\n", sum.verdict));
    // The gate's line says what its tools said: plain on the report.
    if let Some(line) = &sum.gate.line {
        out.push_str(&format!("{}\n\n", craft_review::plain::plain(line)));
    }
    out.push_str(&coverage(dir, s, sum));
    out.push_str(&dimensions(dir, s, sum));
    let gate = craft_review::gate::section(&s.gate);
    if !gate.is_empty() {
        out.push_str(&format!("\n{}", gate.trim_end_matches('\n')));
        out.push('\n');
    }
    out.push_str(&section(sum, "Confirmed", Tier::Confirmed));
    out.push_str(&section(sum, "Suspected", Tier::Suspected));
    out.push_str(&section(
        sum,
        "Unverified at Medium and above (their verifier gave no verdict)",
        Tier::Unverified,
    ));
    if let Some(m) = &s.memory {
        out.push_str(&m.report());
    }
    out
}
