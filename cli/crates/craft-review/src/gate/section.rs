//! The gate as a report states it: per profile its status and what ran, the red checks, the tools
//! not installed and what was skipped — never silent, so "no gate line" cannot read as a clean one.

use super::{Gate, Status};
use crate::plain::plain;

fn status(s: Status) -> &'static str {
    match s {
        Status::Pass => "pass",
        Status::Fail => "FAIL",
        Status::Unknown => "unknown",
        Status::Nothing => "nothing to gate",
    }
}

/// The report's gate section; empty when no profile of the run has a gate.
#[must_use]
pub fn section(gate: &Gate) -> String {
    if gate.tracks.is_empty() {
        return if gate.skipped.is_empty() {
            String::new()
        } else {
            format!("## Gate\n\nNot run: {}.\n\n", plain(&gate.skipped))
        };
    }
    let mut out = String::from("## Gate\n\n");
    if let Some(note) = gate.unread_note() {
        out.push_str(&format!("⚠️ {note}.\n\n"));
    }
    if !gate.from.is_empty() {
        out.push_str(&format!(
            "Run once for the whole change by the launching run (`{}`), not by this one; its tool seeds on this run's files reached the lenses.\n\n",
            gate.from
        ));
    }
    for t in &gate.tracks {
        // What the tools said — a failed check's output, a note — is plain on the report.
        let ran = if t.provenance.is_empty() {
            "nothing ran".to_owned()
        } else {
            plain(&t.provenance)
        };
        out.push_str(&format!(
            "- **{}**: {} — {ran}\n",
            t.profile,
            status(t.status)
        ));
        for c in &t.failed_checks {
            out.push_str(&format!("  - Failed: {}\n", plain(c)));
        }
        if !t.missing.is_empty() {
            let went_on = if gate.whole {
                "the audit"
            } else {
                "the review"
            };
            out.push_str(&format!(
                "  - Not installed, skipped ({went_on} went on without them): {}\n",
                t.missing.join(", ")
            ));
        }
        for n in &t.notes {
            out.push_str(&format!("  - {}\n", plain(n)));
        }
        if t.seeds > 0 {
            out.push_str(&format!(
                "  - {} tool finding(s) seeded for the lenses and the verifiers\n",
                t.seeds
            ));
        }
    }
    out.push('\n');
    out
}
