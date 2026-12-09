//! What the check says it did: the blocks, the checked and the skipped by reason, the passed and the failed by class,
//! each failure past a fragment at its Markdown line. A fragment is counted, not told: its errors are the names the
//! block leans on, well over a hundred lines no one acts on.

use std::collections::BTreeMap;
use std::io::{self, Write};

use super::classify::Class;
use super::judge::Judged;

/// The counts, then each failed block past a fragment under its class.
pub fn counts(
    out: &mut dyn Write,
    total: usize,
    skipped: &[String],
    judged: &Judged,
) -> io::Result<()> {
    let mut reasons: BTreeMap<&str, usize> = BTreeMap::new();
    for why in skipped {
        *reasons.entry(why.as_str()).or_default() += 1;
    }
    let failed: usize = judged.failed.values().map(Vec::len).sum();
    writeln!(
        out,
        "{total} rust blocks in skills/: {} checked, {} skipped",
        total - skipped.len(),
        skipped.len()
    )?;
    for (why, n) in &reasons {
        writeln!(out, "  skipped {n:>3}  {why}")?;
    }
    writeln!(out, "  passed  {:>3}", judged.passed)?;
    writeln!(out, "  failed  {failed:>3}")?;
    for (class, blocks) in &judged.failed {
        writeln!(out, "    {:>3}  {}", blocks.len(), class.label())?;
    }
    for (class, blocks) in judged.failed.iter().filter(|(c, _)| **c != Class::Fragment) {
        for lines in blocks {
            for line in lines {
                writeln!(out, "{:<20}  {line}", class.label())?;
            }
        }
    }
    Ok(())
}
