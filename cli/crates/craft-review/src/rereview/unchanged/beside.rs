//! The runs beside the one of a round whose verdict may be kept: what each left since that round
//! started, read from its own files (realm @nick/craft, node #1054).

use std::io::ErrorKind;
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::de::IgnoredAny;

use crate::chain;
use crate::rereview::PriorRun;

/// What a run beside the round says of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Said {
    /// Nothing, or it is of another branch or commit.
    Nothing,
    /// The verdict no longer stands, for what the run did, as a reason says it.
    Ended(&'static str),
    /// It may be of this branch on this commit, and what it came to cannot be told.
    Unreadable,
}

/// Why the verdict of `prior` no longer stands, as `why` words what the first run beside it that
/// says so `said`, each asked with the time `prior` started; `None` when none does.
pub(super) fn find(
    prior: &PriorRun,
    said: impl Fn(&Path, u64) -> Said,
    why: impl Fn(Said, &str) -> Option<String>,
) -> Option<String> {
    let dir = Path::new(&prior.dir);
    let started = chain::read_record(dir).map_or(0, |r| r.order());
    let Some(runs) = dir.parent().and_then(|d| std::fs::read_dir(d).ok()) else {
        return Some(format!(
            "the runs since round {} started cannot be listed, so what they came to on this commit is not known",
            prior.round
        ));
    };
    let mut beside = runs.filter_map(Result::ok).map(|e| e.path());
    beside.find_map(|run| {
        let at = crate::plain::line(&run.display().to_string());
        why(said(&run, started), &at)
    })
}

/// What the `file` of the run in `dir` says, `told` of its text, when it was written at `started`
/// or later. An unreadable one dated later than now is passed over: no round would ever be newer
/// than it.
pub(super) fn since(
    (dir, file): (&Path, &Path),
    started: u64,
    told: impl Fn(&str) -> Said,
) -> Said {
    let Some(written) = written(dir, file).filter(|w| *w >= started) else {
        return Said::Nothing;
    };
    // A file that cannot be read tells no more than an empty one.
    let bytes = std::fs::read(file).unwrap_or_default();
    let told = told(&String::from_utf8_lossy(&bytes));
    if told == Said::Unreadable && written > chain::now_ms() {
        return Said::Nothing;
    }
    told
}

/// When `file` in `dir` was last written, in milliseconds since the epoch; of a directory that
/// cannot be entered, when it last changed; `None` where there is no such file.
fn written(dir: &Path, file: &Path) -> Option<u64> {
    let meta = match std::fs::metadata(file) {
        Err(e) if [ErrorKind::NotFound, ErrorKind::NotADirectory].contains(&e.kind()) => {
            return None;
        }
        Err(_) => std::fs::metadata(dir).ok()?,
        Ok(meta) => meta,
    };
    let since = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

/// What a run's file `text` that does not name `head` says; `None` when it names it. A run on that
/// commit does, so one that does not is of another, unless it breaks off before it names any.
pub(super) fn unnamed(text: &str, head: &str) -> Option<Said> {
    if text.contains(head) {
        return None;
    }
    let whole = || serde_json::from_str::<IgnoredAny>(text).is_ok();
    let another = text.contains("\"head\"") || whole();
    Some(if another {
        Said::Nothing
    } else {
        Said::Unreadable
    })
}
