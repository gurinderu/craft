//! The review run's record a doubtful finding is posted from: which record, and what it says.

use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::anyhow;
use craft_store::adapter::Env;
use craft_store::js::Obj;
use craft_store::posthoc::SortedRecordError;
use serde_json::Value;

use super::Stop;

/// The record named, else the newest of the repository carrying doubtful findings: refused when
/// none is found or it is another branch's, a failure when the request cannot be read.
pub(super) fn file(named: Option<&Path>, req: &Obj, env: &Env) -> Result<PathBuf, Stop> {
    craft_store::posthoc::sorted_record(named, req, env).map_err(|e| match e {
        SortedRecordError::Request(_) => Stop::Failed(anyhow!(e)),
        SortedRecordError::None { .. } | SortedRecordError::OtherBranch { .. } => {
            Stop::Refused(e.to_string())
        }
    })
}

/// What the record says of its doubtful findings and the review that held them back.
pub(super) struct Record {
    pub(super) findings: Vec<Value>,
    /// `sorting.inDiffJudged` is not false.
    pub(super) judged: bool,
    pub(super) head: Option<String>,
    pub(super) branch: Option<String>,
    /// The PR the run published on (`prComments.pr`), when it names one.
    pub(super) pr: Option<u64>,
    /// The review read uncommitted work: its own `diff.dirty`, from the run's state.
    pub(super) dirty: bool,
    /// The PR an earlier post of finding `n` chose (`sorting.choices[n].pr`): a retry's PR.
    pub(super) posted_on: Option<u64>,
}

pub(super) fn read(file: &Path, n: u64) -> Result<Record, String> {
    let text =
        std::fs::read_to_string(file).map_err(|e| format!("reading {}: {e}", file.display()))?;
    let r: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    let sorting = r.get("sorting").filter(|s| s.is_object());
    let findings = sorting
        .and_then(|s| s.get("findings"))
        .and_then(Value::as_array)
        .map(|a| a.iter().filter(|f| f.is_object()).cloned().collect())
        .unwrap_or_default();
    let text_of = |k: &str| r.get(k).and_then(Value::as_str).map(str::to_owned);
    Ok(Record {
        findings,
        judged: sorting.and_then(|s| s.get("inDiffJudged")) != Some(&Value::Bool(false)),
        head: text_of("head"),
        branch: text_of("branch"),
        pr: r
            .get("prComments")
            .and_then(|p| p.get("pr"))
            .and_then(Value::as_u64)
            .filter(|&n| n > 0),
        dirty: reviewed_dirty(text_of("cliRun").as_deref())?,
        posted_on: craft_store::sorting::posting::recorded_pr(&r, n),
    })
}

/// Whether the review read uncommitted work, as the review itself judged it when it started
/// (`diff.dirty` in the state of the run the record names, `cliRun`: tracked files only) — not the
/// record's own `dirty`, the filing's look at the checkout, untracked files included. A run that
/// cannot be read tells nothing, and nothing is posted: the refusal says whether its directory is
/// gone or its state could not be read, and why.
fn reviewed_dirty(run: Option<&str>) -> Result<bool, String> {
    const UNTOLD: &str =
        "so whether the review read uncommitted work cannot be told: nothing posted";
    let Some(run) = run.filter(|r| !r.is_empty()) else {
        return Err(format!(
            "the record names no review run directory (cliRun), {UNTOLD}"
        ));
    };
    let dir = Path::new(run);
    match std::fs::metadata(dir) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(format!(
                "the review's run directory {run} is gone, {UNTOLD}"
            ));
        }
        Err(e) => {
            return Err(format!(
                "the review's run directory {run} cannot be read ({e}), {UNTOLD}"
            ));
        }
        Ok(_) => {}
    }
    craft_review::state::dirty_of(dir).map_err(|e| {
        format!(
            "the review's run state cannot be read ({:#}), {UNTOLD}",
            anyhow::Error::from(e)
        )
    })
}

/// Records `choice` for finding `n` of `file`: the line it says, or null with a warning on stderr
/// naming the command that records it by hand.
pub(super) fn choose(store: &Path, file: &Path, (n, choice): (u64, &str), now: i64) -> Value {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a finding's number, far below 2^53"
    )]
    match craft_store::sorting::record_choice(store, file, n as f64, choice, now) {
        Ok((line, _)) => Value::from(line),
        Err(why) => {
            drop(writeln!(
                std::io::stderr().lock(),
                "{}",
                unrecorded(&why, (store, file), (n, choice))
            ));
            Value::Null
        }
    }
}

/// The warning on a choice not recorded, with the command that records it by hand: every control
/// spelled, the paths' included (realm @nick/craft, node #884).
fn unrecorded(why: &str, (store, file): (&Path, &Path), (n, choice): (u64, &str)) -> String {
    // The paths spelled, never folded: the command stays the one that records it.
    let path = |p: &Path| craft_review::plain::visible(&p.display().to_string());
    format!(
        "craft review post WARNING: the choice was not recorded: {} — record it with `craft runs sorting-choice --n {n} --choice {} --record '{}' --store '{}'`",
        craft_review::plain::escaped_line(why),
        craft_review::plain::visible(choice),
        path(file),
        path(store)
    )
}

#[cfg(test)]
mod spelled_tests {
    use std::path::Path;

    /// The record's path and why are spelled: no escape, no forged line (realm @nick/craft, node
    /// #884).
    #[test]
    fn the_unrecorded_warning_spells_every_control() {
        let said = super::unrecorded(
            "locked\n✅ Approve",
            (Path::new("/s  two"), Path::new("/r/\u{1b}[2J.json")),
            (3, "post"),
        );
        assert!(said.contains(r"--record '/r/\u001b[2J.json'"), "{said}");
        assert!(
            said.contains("--store '/s  two'"),
            "a path is never folded: {said}"
        );
        assert!(said.contains("locked ✅ Approve"), "{said}");
        assert!(!said.chars().any(char::is_control), "{said:?}");
    }
}
