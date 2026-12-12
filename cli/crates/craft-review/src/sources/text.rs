//! What the prepared sources give a run's text, as `integrations/shared/external-source-text.mjs` words it: the
//! lenses' block, the verifiers' block, and the report's section.

use craft_store::js::JsStr;
use serde_json::Value;

use super::{Prepared, Sources};

/// The lenses that judge another system's behaviour — lifecycle, compatibility and races
/// (`EXTERNAL_LENSES`); the general profile (the retired adversarial-review engine's catalogue) has races, what a
/// failed call leaves behind (`ADVERSARIAL_EXTERNAL_LENSES`) and, since it holds one, compatibility (realm @nick/craft,
/// node #552). The runbook lens judges each step against the system it acts on (node #620).
const EXTERNAL_LENSES: [&str; 5] = [
    "reconciler",
    "compat",
    "concurrency",
    "failure-windows",
    "runbook",
];
const GENERAL_EXTERNAL_LENSES: [&str; 3] = ["concurrency", "errors", "compat"];

/// Whether `profile`'s lens `lens` reads the external sources.
#[must_use]
pub fn reads(profile: &str, lens: &str) -> bool {
    if profile == "general" {
        GENERAL_EXTERNAL_LENSES.contains(&lens)
    } else {
        EXTERNAL_LENSES.contains(&lens)
    }
}

/// The lenses' block (`lensSourcesBlock`); empty when nothing was prepared.
#[must_use]
pub fn lens_block(prepared: &[Prepared]) -> String {
    if prepared.is_empty() {
        return String::new();
    }
    let dirs: Vec<String> = prepared
        .iter()
        .map(|p| format!("- {} @ {}: {}", p.system, p.rev, p.dir))
        .collect();
    format!(
        "EXTERNAL SOURCES (read-only — the source of a system this code relies on, at the version \
         the consumer deploys; read it with your own Read, Grep and Glob tools inside that \
         directory, never modify it):\n{}\nA claim about how one of these systems behaves must \
         cite `<dir>/<path>:<line>` under its directory above in `whereChecked`, and the finding \
         names the system in `externalSystem`. For a system not listed here, a claim about how it \
         behaves stands only on that system's source at the deployed version, opened by you; \
         otherwise it is an open question, not a finding.",
        dirs.join("\n")
    )
}

/// The verifiers' block (`verifySourcesBlock`); empty when nothing was prepared.
#[must_use]
pub fn verify_block(prepared: &[Prepared]) -> String {
    if prepared.is_empty() {
        return String::new();
    }
    let at: Vec<String> = prepared
        .iter()
        .map(|p| format!("{} @ {} at {}", p.system, p.rev, p.dir))
        .collect();
    format!(
        "EXTERNAL SOURCES (read-only, the deployed version of each system): {}. A `whereChecked` \
         under one of these directories is that system's own source: open it there to judge the \
         premise.\n",
        at.join("; ")
    )
}

/// The report's section: what was prepared, what was not (reviewed without that context), and the
/// systems findings leaned on that the profile does not name; empty when none of it applies.
#[must_use]
pub fn section(s: &Sources, findings: &[Value]) -> String {
    // A system's name, revision and directory come from the review profile, which `craft init`
    // fills from the reviewed repository's manifests: every control spelled (realm @nick/craft,
    // node #884).
    let v = crate::plain::visible;
    let all = s
        .systems
        .iter()
        .map(|n| v(n))
        .collect::<Vec<_>>()
        .join(", ");
    let mut lines: Vec<String> = s
        .prepared
        .iter()
        .map(|p| {
            format!(
                "- {} @ {} (the review profile's revision): `{}`",
                v(&p.system),
                v(&p.rev),
                v(&p.dir)
            )
        })
        .collect();
    if !s.unreachable.is_empty() {
        lines.push(format!(
            "- ⚠️ the source cache was unreachable ({}) — {all} reviewed without external context",
            s.unreachable
        ));
    }
    if !s.skipped.is_empty() {
        lines.push(format!(
            "- ⚠️ reviewed without external context — {}",
            s.skipped
        ));
    }
    if !s.out_of_budget.is_empty() {
        lines.push(format!(
            "- ⚠️ {}: not prepared — {} — reviewed without external context",
            s.out_of_budget
                .iter()
                .map(|n| v(n))
                .collect::<Vec<_>>()
                .join(", "),
            super::runner::OUT_OF_BUDGET
        ));
    }
    lines.extend(s.failed.iter().map(|f| {
        format!(
            "- ⚠️ {}: {} — reviewed without external context",
            v(&f.system),
            crate::plain::line(&f.error)
        )
    }));
    let mut named: Vec<&str> = Vec::new();
    for n in findings
        .iter()
        .filter_map(|f| f.get("externalSystem")?.as_str())
    {
        let n = n.js_trim();
        let known = s.systems.iter().any(|k| k.eq_ignore_ascii_case(n));
        // A model's text: only a plain system name is printed.
        if super::spec::is_system_name(n) && !known && !named.contains(&n) {
            named.push(n);
        }
    }
    lines.extend(
        named.iter().map(|n| {
            format!("- not recorded: {n} — add it to the review profile with `craft init`")
        }),
    );
    if lines.is_empty() {
        return String::new();
    }
    format!("\n## External sources\n\n{}\n", lines.join("\n"))
}
