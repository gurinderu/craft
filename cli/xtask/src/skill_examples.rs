//! `cargo xtask check-skill-examples`: the rust blocks the skills tell agents to write compile. Each ```` ```rust ````
//! block of `skills/**/*.md` is made a test target of one crate whose dependencies are fixed and locked
//! ([`cargo::CRATE`]) and checked with `cargo check --tests` on the cli/ toolchain. A block is skipped, with its
//! reason, when it is marked an anti-pattern, fenced `ignore`, needs a crate the example crate leaves out, a nightly
//! feature, a bare-metal target or a proc-macro crate ([`skip`]). A failure is classed by its error codes
//! ([`classify`]); only a SUSPECT not in the reviewed baseline ([`baseline`]) fails the check, as does a baseline
//! entry that no longer occurs and a `rust,compile_fail` block that does not fail for real. It attests that the
//! examples compile against the crate's pinned versions, not that they behave as the prose says.

mod baseline;
mod cargo;
mod classify;
mod diags;
mod elide;
mod extract;
mod judge;
mod left_out;
mod report;
mod roles;
mod shape;
mod skip;
mod text;

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use crate::checks::no_arguments;
use crate::cli::{FAILED, PASSED};

pub const NAME: &str = "check-skill-examples";

const SKILLS: &str = "skills";

/// Every Markdown file under `dir`, from `root`, sorted.
fn markdown(root: &Path, dir: &Path, out: &mut Vec<String>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            markdown(root, &path, out)?;
        } else if path.extension().is_some_and(|e| e == "md") {
            let rel = path.strip_prefix(root).unwrap_or(&path);
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// Every rust block of the skills.
fn blocks(root: &Path) -> io::Result<Vec<extract::Block>> {
    let mut files = Vec::new();
    markdown(root, &root.join(SKILLS), &mut files)?;
    files.sort();
    let mut out = Vec::new();
    for file in files {
        out.extend(extract::blocks(
            &file,
            &fs::read_to_string(root.join(&file))?,
        ));
    }
    Ok(out)
}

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

/// What fails the check: the verdict's own problems, cargo kept from the examples (a dependency's error, or a failed
/// run that named no block), and the SUSPECTs against the baseline.
fn problems(
    judged: &judge::Judged,
    checked: &diags::Checked,
    failed: Option<&str>,
    baseline: &BTreeSet<baseline::Signature>,
) -> Vec<String> {
    let mut out = judged.problems.clone();
    if !checked.broken.is_empty() || (failed.is_some() && checked.errors.is_empty()) {
        out.push(format!(
            "cargo check could not check the examples:\n{}{}",
            checked.broken.join("\n"),
            failed.unwrap_or_default()
        ));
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
    let blocks = blocks(root)?;
    let total = blocks.len();
    let (sent, skipped) = sort(blocks);
    let targets: Vec<cargo::Target> = sent
        .iter()
        .map(|s| cargo::Target {
            name: s.name.clone(),
            text: s.shaped.text.clone(),
        })
        .collect();
    let (checked, failed) = cargo::check(root, &cargo::scratch(root), &targets)?;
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
