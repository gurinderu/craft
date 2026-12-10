//! `cargo xtask check-skill-examples`: the rust blocks the skills tell agents to write compile. Each ```` ```rust ````
//! block of `skills/**/*.md` is made a test target of one crate whose dependencies are fixed and locked
//! ([`cargo::CRATE`]) and checked with `cargo check --tests` on the cli/ toolchain. A block is skipped, with its
//! reason, when it is marked an anti-pattern, fenced `ignore`, needs a crate the example crate leaves out, a nightly
//! feature, a bare-metal target or a proc-macro crate ([`skip`]). A failure is classed by its error codes
//! ([`classify`]); of the failures only a SUSPECT not in the reviewed baseline ([`baseline`]) fails the check, beside
//! a baseline entry that no longer occurs, a `rust,compile_fail` block that does not fail for real, and cargo kept
//! from any block. It attests that the examples compile against the crate's pinned versions, not that they behave as
//! the prose says.

mod baseline;
mod cargo;
mod classify;
mod diags;
mod elide;
mod extract;
mod judge;
mod left_out;
mod missing;
mod report;
mod roles;
mod shape;
mod skip;
mod text;

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::Path;

use crate::checks::no_arguments;
use crate::cli::{FAILED, PASSED};
use crate::skills::SKILLS;

pub const NAME: &str = "check-skill-examples";

/// The blocks split into those sent to the compiler and the skips' reasons.
fn sort(blocks: Vec<extract::Block>) -> (Vec<judge::Sent>, Vec<String>) {
    let (mut sent, mut skipped) = (Vec::new(), Vec::new());
    for block in blocks {
        match skip::prepare(&block) {
            skip::Prepared::Skip(why) => skipped.push(why),
            skip::Prepared::Check { lines, expect } => {
                let shaped = shape::shape(&block.at(), &lines);
                let name = format!("skill_example_{:03}", sent.len() + 1);
                sent.push(judge::Sent {
                    name,
                    block,
                    shaped,
                    expect,
                });
            }
        }
    }
    (sent, skipped)
}

/// What fails the check: the verdict's own problems, cargo kept from the examples (a dependency's error, a failed run
/// that named no block, or one that left a block unreached), and the SUSPECTs against the baseline — compared only
/// when cargo reached every block, so a run it cut short does not call the baseline's entries gone.
fn problems(
    judged: &judge::Judged,
    checked: &diags::Checked,
    failed: Option<&str>,
    baseline: &BTreeSet<baseline::Signature>,
) -> Vec<String> {
    let mut out = judged.problems.clone();
    // A compiler killed by a signal printed no JSON of its stop: only cargo's stderr tells it.
    let killed = failed.is_some_and(|f| f.contains("(signal:"));
    let cut_short = judged.unreached || killed || (failed.is_some() && checked.errors.is_empty());
    if !checked.broken.is_empty() || cut_short {
        out.push(format!(
            "cargo check could not check the examples:\n{}{}",
            checked.broken.join("\n"),
            failed.unwrap_or_default()
        ));
        return out;
    }
    out.extend(baseline::compare(&judged.suspects, baseline));
    out
}

pub fn run(
    root: &Path,
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    if let Some(code) = no_arguments(NAME, args, err)? {
        return Ok(code);
    }
    let baseline = match baseline::load(root) {
        Ok(b) => b,
        Err(why) => {
            writeln!(err, "FAIL  {why}")?;
            return Ok(FAILED);
        }
    };
    let blocks = match extract::skills(root, SKILLS) {
        Ok(b) => b,
        Err(e) => {
            writeln!(err, "FAIL  {SKILLS}/ cannot be read: {e}")?;
            return Ok(FAILED);
        }
    };
    let total = blocks.len();
    let (sent, skipped) = sort(blocks);
    let targets: Vec<cargo::Target> = sent
        .iter()
        .map(|s| cargo::Target {
            name: s.name.clone(),
            text: s.shaped.text.clone(),
        })
        .collect();
    let (checked, failed) = match cargo::check(root, &cargo::scratch(root), &targets) {
        Ok(ran) => ran,
        Err(e) => {
            writeln!(
                err,
                "FAIL  cargo check could not run over the examples: {e}"
            )?;
            return Ok(FAILED);
        }
    };
    let judged = judge::judge(&sent, &checked);
    report::counts(out, total, &skipped, &judged)?;
    let problems = problems(&judged, &checked, failed.as_deref(), &baseline);
    for p in &problems {
        writeln!(err, "FAIL  {p}")?;
    }
    Ok(if problems.is_empty() { PASSED } else { FAILED })
}

#[cfg(test)]
mod tests;
