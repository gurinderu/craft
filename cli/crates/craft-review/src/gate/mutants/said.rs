//! What the report says of the change's mutants once their runs are read (realm @nick/craft, node
//! #902): how many survived of how many tested; that each ran only its package's unit tests, so a
//! survivor is one no unit test of its package caught — not proof that no test covers it —, and
//! which package ran its whole suite instead and why; when they did not all fit the budget, "N of M
//! tested" and how those were chosen, naming any changed file none of whose mutants was tested;
//! and whether the run fell short.

use serde_json::Value;

use super::super::lines::Lines;
use super::narrow::Tests;
use super::plan::Plan;
use super::worker::Came;
use super::{findings, not_run};

pub(crate) use read::{Read, read};

mod read;

/// What the run came to: the survivors kept, the report's line, and whether it fell short.
pub(super) fn said(
    (plan, r): (&Plan, &Read),
    workspace: &str,
    lines: &Lines,
    came: Option<&Came>,
) -> (Vec<Value>, Option<String>, bool) {
    if r.tested == 0 && !r.failed.is_empty() && every_failed(plan, r) {
        let each: Vec<String> = r
            .failed
            .iter()
            .map(|(package, cause, log)| format!("`{package}` ({cause}; its log: {log})"))
            .collect();
        let why = format!(
            "the unmutated tree did not build or pass the tests each package's mutants run — {} —, so no mutant's outcome means anything — they run in a copy of the checkout's tracked and unignored files (realm @nick/craft, node #653)",
            each.join(", ")
        );
        return (Vec::new(), Some(not_run(&why)), true);
    }
    let wholes: Vec<&str> = plan
        .packages
        .iter()
        .filter(|p| matches!(p.tests, Tests::Whole { .. }))
        .map(|p| p.name.as_str())
        .collect();
    let (found, neighbours) = findings::of(&r.missed, workspace, lines, &wholes);
    let stopped = !matches!(came, Some(Came::Exited { .. }));
    let whole = r.complete && !stopped && r.failed.is_empty();
    let mut line = format!(
        "mutants of the change: {} survived of {} tested ({} caught, {} timed out, {} unviable)",
        found.len(),
        r.tested,
        r.caught,
        r.timeout,
        r.unviable
    );
    if neighbours > 0 {
        line.push_str(&format!(
            "; {neighbours} more survived in neighbouring functions the change did not touch, left out"
        ));
    }
    line.push_str(&tests_said(plan));
    line.push_str(&sample_said(plan, r, stopped));
    line.push_str(&untested(plan, r, workspace));
    for (package, cause, log) in &r.failed {
        line.push_str(&format!(
            "; the unmutated tree did not build or pass the tests `{package}`'s mutants run ({cause}), so none of them was tested; its log: {log}"
        ));
    }
    for package in &r.empty {
        line.push_str(&format!(
            "; `{package}` has no unit test that ran, so each of its mutants survives its unit tests"
        ));
    }
    if !r.complete || stopped {
        line.push_str(&format!(
            " — run short: {} of {} tested {}, the rest neither survived nor died{}",
            r.tested,
            not_failed(plan, r),
            before(came),
            cut(came)
        ));
    }
    (found, Some(line), !whole)
}

/// Which tests the packages' mutants ran.
fn tests_said(plan: &Plan) -> String {
    let mut unit = Vec::new();
    let mut said = String::new();
    for p in &plan.packages {
        match &p.tests {
            Tests::Unit { args } => unit.push(format!("`{}` {}", p.name, args.join(" "))),
            Tests::Whole { why } => said.push_str(&format!(
                "; `{}`'s mutants ran its whole test suite, its unit tests not told apart: {why}",
                p.name
            )),
        }
    }
    if !unit.is_empty() {
        said.insert_str(0, &format!(
            "; each ran only its own package's unit tests ({}), so a survivor is a mutant no unit test of its package caught, not proof that no test covers it",
            unit.join(", ")
        ));
    }
    said
}

/// Whether every package of `plan` failed its baseline: then nothing ran for any other reason.
fn every_failed(plan: &Plan, r: &Read) -> bool {
    plan.packages.iter().all(|p| failed(r, &p.name))
}

/// How many of how many were tested, and how they were chosen, when the budget left some out: only
/// once the worker came to sample — a run past every package's first, or every run through —, and
/// only for a package whose baseline passed. A failed baseline or a cut run is said where it is.
fn sample_said(plan: &Plan, r: &Read, stopped: bool) -> String {
    let chosen = |of: Option<&str>| -> u32 {
        plan.runs
            .iter()
            .filter(|run| of.is_none_or(|of| run.package == of))
            .map(|run| run.chosen)
            .sum()
    };
    let sampled = plan.runs.len() > plan.packages.len() || (r.complete && !stopped);
    let left_out = plan
        .packages
        .iter()
        .any(|p| chosen(Some(&p.name)) < p.found && !failed(r, &p.name));
    if !sampled || !left_out || chosen(None) >= plan.found {
        return String::new();
    }
    let found = not_failed(plan, r);
    let each: Vec<String> = plan
        .packages
        .iter()
        .filter_map(|p| {
            let each = std::time::Duration::from_millis(p.each_ms?).as_secs_f64();
            Some(format!("`{}` about {each:.1}s", p.name))
        })
        .collect();
    let at = if each.is_empty() {
        "none more fit".to_owned()
    } else {
        format!(
            "as many as the budget held at what one cost, measured on the first ones ({})",
            each.join(", ")
        )
    };
    format!(
        "; {} of {} tested — a sample, as they do not all fit the budget, chosen so each changed file is represented: one mutant of each file first, then the rest in turn across its package's files, {at}",
        r.tested, found
    )
}

/// Whether `package`'s baseline failed.
fn failed(r: &Read, package: &str) -> bool {
    r.failed.iter().any(|(f, _, _)| f == package)
}

/// The plan's mutants less those of a package whose baseline failed: theirs are said beside that
/// baseline, never as left out by the budget or a stop.
fn not_failed(plan: &Plan, r: &Read) -> u32 {
    let lost: u32 = plan
        .packages
        .iter()
        .filter(|p| failed(r, &p.name))
        .map(|p| p.found)
        .sum();
    plan.found.saturating_sub(lost)
}

/// The changed files holding mutants none of which was run to an outcome, at their repository paths.
fn untested(plan: &Plan, r: &Read, workspace: &str) -> String {
    let left: Vec<String> = plan
        .packages
        .iter()
        .flat_map(|p| p.files.iter())
        .filter(|f| !r.files.contains(*f))
        .map(|f| format!("`{}`", findings::at(workspace, f)))
        .collect();
    if left.is_empty() {
        return String::new();
    }
    format!("; no mutant of {} was tested", left.join(", "))
}

/// What a run cut short was tested before: their budget, or a stop.
fn before(came: Option<&Came>) -> String {
    match came {
        Some(Came::TimedOut { secs }) => format!("before their budget ran out after {secs}s"),
        _ => "before it was stopped".into(),
    }
}

/// What cut a run short, beyond a stop or the budget.
fn cut(came: Option<&Came>) -> String {
    match came {
        Some(Came::Broken { message }) => format!(" ({message})"),
        Some(Came::Missing) => " (cargo-mutants was no longer there)".into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests;
