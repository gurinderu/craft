//! How a shadow is said: the report's "Would narrow (shadow)" section and the finished step's
//! `narrowedShadow`, which the run record keeps. A run chained onto no round says neither.

use serde_json::{Value, json};

use super::{Found, Shadow};

/// How many files a pair's line names before it counts the rest.
const FILES_SHOWN: usize = 8;

fn short(head: &str) -> &str {
    head.get(..12).unwrap_or(head)
}

fn files_line(files: &[String]) -> String {
    let shown: Vec<String> = files
        .iter()
        .take(FILES_SHOWN)
        .map(|f| format!("`{f}`"))
        .collect();
    let rest = files.len().saturating_sub(FILES_SHOWN);
    let more = if rest > 0 {
        format!(" … and {rest} more")
    } else {
        String::new()
    };
    format!("{}{more}", shown.join(", "))
}

/// The report's section; empty for a run chained onto no round.
#[must_use]
pub fn section(shadow: &Shadow) -> String {
    let (Some(prior), Some(found)) = (&shadow.prior, &shadow.found) else {
        return String::new();
    };
    let ran = if found.narrowed {
        "of what this round read"
    } else {
        "this round ran every lens"
    };
    let mut out = format!(
        "\n## Would narrow (shadow)\n\nWhat a round reading only what the prior round did not read completely would have skipped; {ran}.\n\n"
    );
    if !shadow.held.is_empty() {
        out.push_str(&format!(
            "Nothing would narrow against round {}: {}.\n",
            prior.round,
            shadow.held.join("; ")
        ));
        return out;
    }
    if found.pairs.is_empty() {
        out.push_str(&format!(
            "Nothing would narrow: no lens read of this round repeats one round {} completed at the same file, memory, brief and model.\n",
            prior.round
        ));
    }
    for p in &found.pairs {
        out.push_str(&format!(
            "- `{}:{}` — {} — read in round {} at `{}` — {}\n",
            p.profile,
            p.lens,
            files_line(&p.files),
            p.round,
            short(&p.head),
            p.reason
        ));
    }
    out.push_str(&kept_line(found));
    out.push_str(&saving_line(found));
    out
}

fn kept_line(found: &Found) -> String {
    if found.kept.is_empty() {
        return String::new();
    }
    let why: Vec<String> = found.kept.iter().map(|(k, n)| format!("{n} {k}")).collect();
    format!("\nFile reads it would still run: {}.\n", why.join(", "))
}

fn saving_line(found: &Found) -> String {
    match (found.saving_usd, found.saving_unknown.as_str()) {
        (Some(usd), _) => format!(
            "\nEstimated saving: ${usd:.2}, each task's price shared out over the files it was given.\n"
        ),
        (None, "") => String::new(),
        (None, why) => format!("\nSaving unknown: {why}.\n"),
    }
}

/// The finished step's `narrowedShadow`: the pairs counted, their files, the reasons, the reads
/// kept by why and the saving — a number, or `null` with why it is unknown; `None` for a run
/// chained onto no round.
#[must_use]
pub fn step_field(shadow: &Shadow) -> Option<Value> {
    let (prior, found) = (shadow.prior.as_ref()?, shadow.found.as_ref()?);
    let mut reasons = std::collections::BTreeMap::<&str, usize>::new();
    for p in &found.pairs {
        *reasons.entry(p.reason.as_str()).or_default() += 1;
    }
    let files: usize = found.pairs.iter().map(|p| p.files.len()).sum();
    let mut v = json!({
        "priorRound": prior.round, "priorHead": prior.head,
        "pairs": found.pairs.len(), "files": files, "reasons": reasons, "kept": found.kept,
        "held": shadow.held, "savingUsd": found.saving_usd,
    });
    if let (Some(o), false) = (v.as_object_mut(), found.saving_unknown.is_empty()) {
        o.insert("savingUnknown".into(), json!(found.saving_unknown));
    }
    Some(v)
}
