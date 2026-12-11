//! A finished pass as the host receives it: the report, the record, the unread paths and the
//! unverified Low and Info findings, each written into the run directory; then its record filed
//! when the run records, a record that did not land leading the report written again; and the
//! step naming them, kept in `finished.json` for a host that lost it.

use std::path::{Path, PathBuf};

use craft_review::filing::Writer;
use craft_review::plain::visible;
use craft_review::profile::Profile;
use serde_json::{Value, json};

use crate::AuditError;
use crate::report::{self, Summary, UNREAD, UNVERIFIED};
use crate::state::AuditState;

use super::{filing, halt};

/// Where the finished pass's report is written.
#[must_use]
pub fn report_path(dir: &Path) -> PathBuf {
    dir.join("report.md")
}

/// Where its record is written.
#[must_use]
pub fn record_path(dir: &Path) -> PathBuf {
    dir.join("record.json")
}

/// Where the paths it left unread are listed, one a line.
#[must_use]
pub fn unread_path(dir: &Path) -> PathBuf {
    dir.join(UNREAD)
}

/// Where its unverified Low and Info findings are listed.
#[must_use]
pub fn unverified_path(dir: &Path) -> PathBuf {
    dir.join(UNVERIFIED)
}

/// Where its finished step is kept.
#[must_use]
pub fn finished_path(dir: &Path) -> PathBuf {
    dir.join("finished.json")
}

fn write(path: PathBuf, text: &str) -> Result<(), AuditError> {
    std::fs::write(&path, text).map_err(|source| AuditError::Unwritable { path, source })
}

/// `unread.txt`'s text, none when nothing was left unread: one path a line, each spelled as the
/// repository wrote it, every control shown — no name forges a line or reaches the reader's
/// terminal as an escape, and two names stay apart (realm @nick/craft, node #884).
fn unread_text(paths: &[String]) -> Option<String> {
    (!paths.is_empty()).then(|| {
        let shown: Vec<String> = paths.iter().map(|p| visible(p)).collect();
        format!("{}\n", shown.join("\n"))
    })
}

/// Markdown the session reads, plain line by line ([`craft_review::plain::block`]): the backstop of
/// every section, so what an agent, a host or a tool wrote never reaches the file as an escape.
fn markdown(path: PathBuf, text: &str) -> Result<(), AuditError> {
    write(path, &craft_review::plain::block(text))
}

/// `text` at `path` when there is any, else no file there: a later pass that read all removes
/// the list an earlier one left.
fn list(path: PathBuf, text: Option<String>) -> Result<(), AuditError> {
    if let Some(t) = text {
        return write(path, &t);
    }
    drop(std::fs::remove_file(&path));
    Ok(())
}

/// Ends the pass of `s` in `dir`: writes what it says, files its record, and returns its step.
///
/// # Errors
/// When the filing's attempt or a file cannot be written.
pub(super) fn end(
    dir: &Path,
    s: &AuditState,
    profiles: &[Profile],
    w: &dyn Writer,
) -> Result<Value, AuditError> {
    let sum = report::summary(s, profiles);
    let record = crate::record::run_record(s, &sum);
    // Every file the run directory holds is written before the store's write, so a write that
    // fails leaves no landed record unkept. The report keeps what this pass's last filing lost
    // until the store answers, and is written again only when the answer changes what it says.
    let before = filing::read(dir).filter(|f| f.pass == s.pass);
    let (lost, refile) = before.map_or((Vec::new(), false), |f| (f.lost, f.record != "filed"));
    let text = report::markdown(dir, s, &sum, &lost, refile);
    markdown(report_path(dir), &text)?;
    write(record_path(dir), &format!("{record:#}\n"))?;
    list(unread_path(dir), unread_text(&sum.unread))?;
    if let Some(held) = report::unverified::list(&sum) {
        markdown(unverified_path(dir), &held)?;
    } else {
        list(unverified_path(dir), None)?;
    }
    let filed = filing::file(dir, s, &record, w)?;
    if let Some(f) = &filed {
        let after = report::markdown(dir, s, &sum, &f.lost, f.record != "filed");
        if after != text {
            markdown(report_path(dir), &after)?;
        }
        filing::keep(dir, f)?;
    }
    let out = step(dir, s, &sum, filed.as_ref());
    write(finished_path(dir), &format!("{out:#}\n"))?;
    Ok(out)
}

/// The finished step: the verdict, where the report and record are, what is unread and how to
/// read it or file a record that did not land, the held findings, what filing the record did, and what the host said.
fn step(dir: &Path, s: &AuditState, sum: &Summary, filed: Option<&filing::Filed>) -> Value {
    let path = |p: PathBuf| p.display().to_string();
    let mut out = json!({
        "run": path(dir.to_owned()),
        "done": true,
        "phase": s.phase,
        "pass": s.pass,
        "verdict": sum.verdict,
        "report": path(report_path(dir)),
        "recordFile": path(record_path(dir)),
    });
    let Some(o) = out.as_object_mut() else {
        return out;
    };
    // What the mechanical gate says of the verdict: red, or unknown and holding it.
    if let Some(line) = &sum.gate.line {
        o.insert("line".into(), json!(line));
    }
    if !sum.unread.is_empty() {
        o.insert(
            "unread".into(),
            json!({"count": sum.not_read(), "file": path(unread_path(dir))}),
        );
    }
    if !sum.unjudged.is_empty() {
        o.insert("unjudged".into(), json!(sum.unjudged.len()));
    }
    if !sum.gone.unverifiable.is_empty() {
        o.insert("unverifiable".into(), json!(sum.gone.unverifiable.len()));
    }
    // The dimensions that did not run, each with why: one the run could have run holds it at Warning.
    let not_run: Vec<String> = sum
        .dimensions
        .iter()
        .filter(|d| d.not_run())
        .map(crate::dimensions::Said::line)
        .collect();
    if !not_run.is_empty() {
        o.insert("dimensionsNotRun".into(), json!(not_run));
    }
    // A resume reads what is left, or files again a record that did not land.
    if sum.incomplete() || filed.is_some_and(|f| f.record != "filed") {
        o.insert("resume".into(), json!(s.args.resume(dir)));
    }
    let held = sum.held().len();
    if held > 0 {
        o.insert(
            "unverifiedLow".into(),
            json!({"count": held, "file": path(unverified_path(dir))}),
        );
    }
    if let Some(f) = filed {
        o.insert("filing".into(), json!(f));
    }
    halt::said(&mut out, s);
    out
}

#[cfg(test)]
#[path = "finish_unread_tests.rs"]
mod unread_tests;
