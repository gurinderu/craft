//! What the compiler said of each checked block, judged: passed, failed by class, a `compile_fail` block that did
//! not fail for real, and the SUSPECT signatures the baseline is compared with.

use std::collections::{BTreeMap, BTreeSet};

use super::baseline::Signature;
use super::classify::{Class, Kind, class, kind};
use super::diags::{Checked, Diag};
use super::extract::Block;
use super::shape::Shaped;
use super::skip::Expect;

/// A block sent to the compiler.
pub struct Sent {
    pub name: String,
    pub block: Block,
    pub shaped: Shaped,
    pub expect: Expect,
}

/// The verdict over every block sent.
#[derive(Debug, Default)]
pub struct Judged {
    pub passed: usize,
    /// Each failed block's errors, told at their Markdown lines, by class.
    pub failed: BTreeMap<Class, Vec<Vec<String>>>,
    pub suspects: BTreeSet<Signature>,
    /// Some block the compiler gave no result for: cargo stopped short of it.
    pub unreached: bool,
    /// What fails the check apart from the baseline: a `compile_fail` block that did not fail for real, a block the
    /// compiler never reached.
    pub problems: Vec<String>,
}

/// The signature of the SUSPECT error `d` in `sent`.
fn signature(sent: &Sent, d: &Diag) -> Signature {
    let line = d
        .line
        .and_then(|l| sent.shaped.map.get(l).copied().flatten());
    Signature {
        file: sent.block.file.clone(),
        code: d.code.clone().unwrap_or_else(|| d.message.clone()),
        line: line
            .and_then(|l| sent.block.body.get(l))
            .map_or_else(String::new, |t| t.trim().to_owned()),
    }
}

/// Where `d` stands in the Markdown, and what it says.
fn told(sent: &Sent, d: &Diag) -> String {
    let line = d
        .line
        .and_then(|l| sent.shaped.map.get(l).copied().flatten());
    let at = line.map_or_else(
        || sent.block.at(),
        |l| format!("{}:{}", sent.block.file, sent.block.md_line(l)),
    );
    format!(
        "{at}: {} {}",
        d.code.as_deref().unwrap_or("error"),
        d.message
    )
}

/// Whether a `compile_fail` block failed for real: an error past names and the extraction, of a code it names.
fn failed_for_real(errors: &[(Kind, &Diag)], codes: &[String]) -> bool {
    errors.iter().any(|(k, d)| {
        matches!(k, Kind::Suspect | Kind::Annotation)
            && (codes.is_empty() || d.code.as_ref().is_some_and(|c| codes.contains(c)))
    })
}

fn judge_one(sent: &Sent, checked: &Checked, out: &mut Judged) {
    let diags = checked
        .errors
        .get(&sent.name)
        .map(Vec::as_slice)
        .unwrap_or_default();
    let errors: Vec<(Kind, &Diag)> = diags
        .iter()
        .map(|d| (kind(d, &sent.shaped, &checked.roots), d))
        .collect();
    let kinds: Vec<Kind> = errors.iter().map(|(k, _)| *k).collect();
    let reached = !diags.is_empty() || checked.clean.contains(&sent.name);
    if !reached {
        out.unreached = true;
        out.problems.push(format!(
            "{}: the compiler gave no result for it",
            sent.block.at()
        ));
        return;
    }
    if let Expect::Fails(codes) = &sent.expect {
        if failed_for_real(&errors, codes) {
            out.passed += 1;
            return;
        }
        let named = if codes.is_empty() {
            String::new()
        } else {
            format!(" with {}", codes.join("/"))
        };
        out.problems.push(format!(
            "{}: rust,compile_fail but it did not fail for real{named} (only unresolved names or the extraction's own errors, if any)",
            sent.block.at()
        ));
        return;
    }
    let Some(class) = class(&kinds) else {
        out.passed += 1;
        return;
    };
    let top = kinds.iter().max().copied().unwrap_or(Kind::Ignored);
    let worst: Vec<&Diag> = errors
        .iter()
        .filter(|(k, _)| *k == top)
        .map(|(_, d)| *d)
        .collect();
    // A SUSPECT block is told by each of its SUSPECT errors; any other by its first.
    let shown = if class == Class::Suspect {
        worst.len()
    } else {
        1
    };
    let told: Vec<String> = worst.iter().take(shown).map(|d| told(sent, d)).collect();
    out.failed.entry(class).or_default().push(told);
    if class == Class::Suspect {
        out.suspects
            .extend(worst.iter().map(|d| signature(sent, d)));
    }
}

/// The verdict over `sent`, from what the compiler said.
pub fn judge(sent: &[Sent], checked: &Checked) -> Judged {
    let mut out = Judged::default();
    for s in sent {
        judge_one(s, checked, &mut out);
    }
    out
}
