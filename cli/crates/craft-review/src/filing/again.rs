//! The INCOMPLETE record of a stopped segment filed again where a recovery's own filing may not
//! have landed — a plain submit refused on a run that recovery marked stopped: the record is
//! filed when no attempt was made, sent again as a retry when the last one failed, under the stop's
//! identity, so the store answers `already filed` for an attempt that did land however late, and
//! left alone once it is filed. Unlike [`super::unfinished`], which files a segment's stop once,
//! it says which of these it found. A resume, or a submit that goes on past the stop, files a
//! failed stop record again too, from the stop it kept (realm @nick/craft, node #875).

use std::path::Path;

use super::kept::load;
use super::unfinished::{file_aside, file_stop, set_aside};
use super::{Record, Writer};

/// What filing a stopped segment's record again did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Again {
    /// It landed now, first or as a retry of a failed attempt; what its write said beside it.
    Landed(Vec<String>),
    /// The retry found the record an earlier attempt landed, its failure only said: nothing was
    /// filed now; what its write said beside it.
    Found(Vec<String>),
    /// It did not land, again or at its first attempt: why.
    Failed(Vec<String>),
    /// The segment's record was in the store already: nothing was sent.
    FiledAlready,
    /// The binary ended the segment itself, so its own record is the segment's, not an
    /// INCOMPLETE one: nothing was sent.
    Ended,
    /// The run stands in a segment a resume set its stopped part aside for and has not moved: that
    /// part's record is the stop's, and it landed already; nothing was sent (realm @nick/craft,
    /// node #883). One still waiting is filed now, said as any other attempt.
    Aside,
    /// The run files no telemetry.
    NoRecord,
}

/// Files again the INCOMPLETE record of the stopped segment of the run in `run`, its `notRun`
/// lines saying why it stopped ([`Again`]), and ensures the incomplete round link is left,
/// returning any round-link failure apart from telemetry losses.
pub fn unfinished_again_apart(
    run: &Path,
    not_run: &[&str],
    w: &dyn Writer,
) -> (Again, Option<String>) {
    let unlinked = crate::rereview::interrupted::file_saved(run);
    (record_again(run, not_run, w), unlinked)
}

/// Files again the INCOMPLETE record of the stopped segment of the run in `run`, its `notRun`
/// lines saying why it stopped ([`Again`]), and leaves its incomplete round link.
pub fn unfinished_again(run: &Path, not_run: &[&str], w: &dyn Writer) -> Again {
    unfinished_again_apart(run, not_run, w).0
}

fn record_again(run: &Path, not_run: &[&str], w: &dyn Writer) -> Again {
    let Some(mut filing) = load(run) else {
        return Again::NoRecord;
    };
    if filing.finished.is_some() {
        return Again::Ended;
    }
    if filing.record == Record::Filed {
        return Again::FiledAlready;
    }
    if set_aside(run, &filing) {
        return match file_aside(run, &mut filing, w) {
            None => Again::Aside,
            Some(lost) if filing.pending.is_empty() => Again::Landed(lost),
            Some(lost) => Again::Failed(lost),
        };
    }
    let stopped = file_stop(run, &mut filing, not_run, w);
    if filing.record != Record::Filed {
        Again::Failed(stopped.lost)
    } else if stopped.found {
        Again::Found(stopped.lost)
    } else {
        Again::Landed(stopped.lost)
    }
}
