//! The section a run's answer leads with when a write of its telemetry could not be confirmed, as
//! `telemetryLostSection` in `integrations/shared/review-coverage.mjs` words it: "" when every write
//! landed; a landed record whose run directory did not fold, and a record waiting in a filing
//! intent retained over a conflict, are counted apart, and the waiting one keeps the store's remedy
//! whole as long as it ends within the line's 4000-unit ceiling.

use crate::js::{JsStr, JsString};

/// What a line opens with when the run's record waits in a filing intent retained over a
/// conflicting record: not lost — it lands once the conflict is cleared as the line says — and not
/// landed either (`RECORD_WAITS` in `review-coverage.mjs`).
pub const RECORD_WAITS: &str = "the run record (it waits in a conflicting filing intent)";

/// The section over `lost`, each `<what> — <why>`; "" when it holds none.
#[must_use]
pub fn section(lost: &[String]) -> String {
    let lines: Vec<&String> = lost.iter().filter(|l| !l.js_trim().is_empty()).collect();
    if lines.is_empty() {
        return String::new();
    }
    let landed = lines
        .iter()
        .filter(|l| l.starts_with("the run directory (the record itself landed)"))
        .count();
    let waiting = lines.iter().filter(|l| l.starts_with(RECORD_WAITS)).count();
    let unconfirmed = lines.len() - landed - waiting;
    let (title, head) = if unconfirmed > 0 {
        (
            "## ⚠️ Telemetry lost",
            format!(
                "{unconfirmed} record write(s)/read(s) for this run could not be confirmed, so the run store may be missing or incomplete for it. Read the verdict below — not the store — for what this run actually did."
            ),
        )
    } else if waiting > 0 {
        (
            "## ⚠️ Telemetry incomplete",
            "This run's record waits in a filing intent retained over a conflicting record, so the store does not list it yet; the line below says where it waits and how to let it land. Read the verdict below for what this run actually did.".to_owned(),
        )
    } else {
        let dirs = if landed == 1 {
            "directory"
        } else {
            "directories"
        };
        (
            "## ⚠️ Telemetry incomplete",
            format!(
                "This run's record is in the store, but {landed} run {dirs} could not be folded into it, so what those held is not there. Read the verdict below for what this run actually did."
            ),
        )
    };
    let mut out = vec![title.to_owned(), head];
    out.extend(lines.iter().map(|l| format!("- {}", bounded(l))));
    out.push(String::new());
    out.push(String::new());
    out.join("\n")
}

/// A line flattened and cut at 300 UTF-16 units; a waiting record's kept to the end of the store's
/// remedy, the backquoted `jq` command, the prose after it cut at 300 more and the whole never past
/// 4000 — `bounded` in `review-coverage.mjs`, unit for unit.
fn bounded(l: &str) -> String {
    let flat: Vec<u16> = flat(l).encode_utf16().collect();
    let keep = if l.starts_with(RECORD_WAITS) {
        let end = remedy_end(&flat).map_or(0, |e| e + 1);
        (end + 300).clamp(300, 4000)
    } else {
        300
    };
    let cut = flat.into_iter().take(keep).collect();
    JsString::from_utf16(cut).to_utf8_lossy()
}

/// Where the backquote closing the `` `jq `` command stands, in UTF-16 units.
fn remedy_end(flat: &[u16]) -> Option<usize> {
    let open: Vec<u16> = "`jq ".encode_utf16().collect();
    let at = flat
        .windows(open.len())
        .position(|w| w == open.as_slice())?;
    let tick = u16::from(b'`');
    let after = flat.get(at + 1..)?;
    after.iter().position(|&u| u == tick).map(|p| at + 1 + p)
}

/// `l.replace(/[\r\n]+/g, ' ')`: each run of line breaks one space.
fn flat(l: &str) -> String {
    let mut out = String::with_capacity(l.len());
    let mut in_break = false;
    for c in l.chars() {
        let brk = matches!(c, '\r' | '\n');
        if !brk {
            out.push(c);
        } else if !in_break {
            out.push(' ');
        }
        in_break = brk;
    }
    out
}

#[cfg(test)]
mod tests;
