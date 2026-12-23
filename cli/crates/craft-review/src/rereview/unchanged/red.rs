//! Whether a red gate has ended a run of this branch on the very commit a round read since that
//! round started. A plain run so ended files nothing for the next round, and a `fresh` one a marker
//! a `fresh` delta steps past, so the runs themselves are looked at, not the chain (realm
//! @nick/craft, node #1054).

use std::io::ErrorKind;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Deserialize;
use serde::de::IgnoredAny;

use crate::chain;
use crate::gate::Status;
use crate::rereview::{Chain, PriorRun};
use crate::state::{STATE_VERSION, state_path};

/// What a run's state says of whether a red gate ended it on the commit asked of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Said {
    /// It did not, or the run is none of this chain on that commit.
    No,
    Red,
    /// The run may be of this chain on that commit, and its gate cannot be told.
    Unreadable,
}

/// Why the verdict of `prior` no longer stands for `chain`: a run beside it that a red gate ended
/// on its commit since it started, or one whose state cannot be read and may be such a run. Only
/// the states written since are read; so each counts until the round read for it, which is newer.
pub(super) fn since(chain: &Chain, prior: &PriorRun) -> Option<String> {
    let dir = Path::new(&prior.dir);
    let started = chain::read_record(dir).map_or(0, |r| r.order());
    let n = prior.round;
    let Some(runs) = dir.parent().and_then(|d| std::fs::read_dir(d).ok()) else {
        return Some(format!(
            "the runs since round {n} started cannot be listed, so a red gate may have ended one on this commit"
        ));
    };
    runs.filter_map(Result::ok).find_map(|e| {
        let run = e.path();
        let at = crate::plain::line(&run.display().to_string());
        match said(&run, started, chain, &prior.head) {
            Said::No => None,
            Said::Red => Some(format!(
                "a run on this very commit was ended by a red gate since round {n} started (run {at})"
            )),
            Said::Unreadable => Some(format!(
                "the state of a run since round {n} started cannot be read by this craft, so a red gate may have ended it on this commit (run {at})"
            )),
        }
    })
}

/// What the run in `dir` says, when its state was written at `started` or later. An unreadable one
/// dated later than now is passed over: no round would ever be newer than it.
fn said(dir: &Path, started: u64, chain: &Chain, head: &str) -> Said {
    let Some(written) = written(dir).filter(|w| *w >= started) else {
        return Said::No;
    };
    // A state that cannot be read tells no more than an empty one.
    let bytes = std::fs::read(state_path(dir)).unwrap_or_default();
    let told = told(&String::from_utf8_lossy(&bytes), chain, head);
    if told == Said::Unreadable && written > chain::now_ms() {
        return Said::No;
    }
    told
}

/// When the state in `dir` was last written, in milliseconds since the epoch; of a directory that
/// cannot be entered, when it last changed; `None` where there is no run.
fn written(dir: &Path) -> Option<u64> {
    let meta = match std::fs::metadata(state_path(dir)) {
        Err(e) if [ErrorKind::NotFound, ErrorKind::NotADirectory].contains(&e.kind()) => {
            return None;
        }
        Err(_) => std::fs::metadata(dir).ok()?,
        Ok(meta) => meta,
    };
    let at: SystemTime = meta.modified().ok()?;
    let since = at.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

/// What of a run's state tells whose it is and how its gate came out, whatever craft wrote it; an
/// audit's and a triage's have no chain and no diff.
#[derive(Deserialize)]
struct Only {
    version: u32,
    chain: Option<OnlyChain>,
    diff: Option<OnlyDiff>,
    #[serde(default)]
    gate: OnlyGate,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct OnlyChain {
    repo: String,
    branch: Option<String>,
    scope: String,
    nested: bool,
}

#[derive(Deserialize)]
struct OnlyDiff {
    head: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct OnlyGate {
    tracks: Vec<OnlyTrack>,
}

#[derive(Deserialize)]
struct OnlyTrack {
    status: Status,
}

/// What the state `text` says of a run of `chain` on `head`. A run on that commit names it, so a
/// state that does not is of another, unless it breaks off before it names any.
fn told(text: &str, chain: &Chain, head: &str) -> Said {
    if !text.contains(head) {
        let whole = || serde_json::from_str::<IgnoredAny>(text).is_ok();
        let another = text.contains("\"head\"") || whole();
        return if another { Said::No } else { Said::Unreadable };
    }
    let Ok(run) = serde_json::from_str::<Only>(text) else {
        return Said::Unreadable;
    };
    let (Some(of), Some(diff)) = (&run.chain, &run.diff) else {
        // Another kind's run, or a review older than the chains.
        return Said::No;
    };
    let ours = !of.nested
        && diff.head == head
        && (&of.repo, &of.branch, &of.scope) == (&chain.repo, &chain.branch, &chain.scope);
    if !ours {
        Said::No
    } else if run.version != STATE_VERSION {
        Said::Unreadable
    } else if run.gate.tracks.iter().any(|t| t.status == Status::Fail) {
        Said::Red
    } else {
        Said::No
    }
}
