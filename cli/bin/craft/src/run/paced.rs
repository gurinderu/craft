//! The pace of a run's tasks against a provider's request-rate refusals (realm @nick/craft, node
//! #889; `craft_agent::pace`): kept in the run's directory once it moves, so a resume starts at
//! the widths the run reached; and each move said as one progress line.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use craft_agent::pace::Pace;
use craft_review::plain;
use serde::{Deserialize, Serialize};

/// `<run>/host-pace.json`: `{"widths":{"<model>":n}}`, the host's own model as `""`.
pub(crate) fn file(run: &Path) -> PathBuf {
    run.join("host-pace.json")
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    widths: BTreeMap<String, usize>,
}

/// The run's pace under `ceiling` (`--concurrency`): the widths it kept, each held to the
/// ceiling; every model at the ceiling when it kept none — a run from before the pace, too. A file
/// that cannot be read is said and read as none.
pub(crate) fn load(run: &Path, ceiling: NonZeroUsize, log: &dyn Fn(&str)) -> Pace {
    let path = file(run);
    let kept = match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str::<Kept>(&text).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Kept::default()),
        Err(e) => Err(e.to_string()),
    };
    let kept = kept.unwrap_or_else(|why| {
        log(&format!(
            "⚠️ the run's pace in {} could not be read ({why}); its tasks start at {ceiling} at once",
            path.display()
        ));
        Kept::default()
    });
    Pace::resumed(ceiling, kept.widths)
}

/// The variable a debug build's first backoff wait is set by, in milliseconds.
#[cfg(any(debug_assertions, test))]
const BACKOFF_VAR: &str = "CRAFT_PACE_BACKOFF_MS";

/// The pace's first backoff wait [`BACKOFF_VAR`] sets, in a debug build: the binary's integration
/// tests run one, and wait no backoff out; `None` when it is unset or not a number.
#[cfg(debug_assertions)]
pub(crate) fn backoff_set() -> Option<Duration> {
    backoff_in(true, std::env::var(BACKOFF_VAR).ok().as_deref())
}

/// No first backoff wait is set in a release build, whatever the environment says: the read does
/// not exist there, so a shipped binary never waits less than the pace's own
/// (`craft_agent::pace::BACKOFF_BASE`) and no setting makes it hammer a provider (realm
/// @nick/craft, node #889).
#[cfg(not(debug_assertions))]
pub(crate) const fn backoff_set() -> Option<Duration> {
    None
}

/// The first backoff wait `value` sets, in a debug build (`debug`) alone.
#[cfg(any(debug_assertions, test))]
fn backoff_in(debug: bool, value: Option<&str>) -> Option<Duration> {
    if !debug {
        return None;
    }
    value?.trim().parse().ok().map(Duration::from_millis)
}

/// Keeps `pace`'s widths in the run, for its resume.
pub(crate) fn save(run: &Path, pace: &Pace) -> std::io::Result<()> {
    let kept = Kept {
        widths: pace.widths(),
    };
    let text = format!("{}\n", serde_json::to_string_pretty(&kept)?);
    let (path, tmp) = (file(run), run.join("host-pace.json.tmp"));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, &path)
}

/// The progress line of a move of `model`'s lane from `from` to `to` at once, `wait` before its
/// next start after the refusal `said`.
pub(crate) fn line(
    model: Option<&str>,
    (from, to): (usize, usize),
    wait: Option<Duration>,
    said: Option<&str>,
) -> String {
    let model = model.map_or_else(|| "the host's model".to_owned(), plain::line);
    let said = said.map_or_else(String::new, |s| format!(" ({})", plain::line(s)));
    let wait = wait.map_or_else(String::new, |w| {
        format!("; its next task starts in {:.1}s", w.as_secs_f64())
    });
    match to.cmp(&from) {
        Ordering::Greater => format!("⏫ {model}: {to} task(s) at once now, was {from}"),
        Ordering::Less => format!(
            "⏬ {model}: the provider refused for its request rate{said} — {to} task(s) at once now, was {from}{wait}"
        ),
        Ordering::Equal => format!(
            "⏳ {model}: the provider refused again for its request rate{said} — {to} task(s) at once{wait}"
        ),
    }
}

#[cfg(test)]
#[path = "paced_tests.rs"]
mod tests;
