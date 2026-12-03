//! The INCOMPLETE record of a stopped segment filed again where a recovery's own filing may not
//! have landed — a plain submit refused on a run that recovery marked stopped: the record is
//! filed when no attempt was made, sent again as a retry when the last one failed, so the store
//! answers `already filed` for an attempt that did land, and left alone once it is filed. Unlike
//! [`super::unfinished`], which files a segment's stop once and leaves a failed record to the
//! resume, it says which of these it found.

use std::path::Path;

use super::kept::load;
use super::unfinished::file_stop;
use super::{Record, Writer};

/// What filing a stopped segment's record again did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Again {
    /// It landed now, first or as a retry of a failed attempt; what its write said beside it.
    Landed(Vec<String>),
    /// It did not land, again or at its first attempt: why.
    Failed(Vec<String>),
    /// The segment's record was in the store already: nothing was sent.
    FiledAlready,
    /// The binary ended the segment itself, so its own record is the segment's, not an
    /// INCOMPLETE one: nothing was sent.
    Ended,
    /// The run files no telemetry.
    NoRecord,
}

/// Files again the INCOMPLETE record of the stopped segment of the run in `run`, its `notRun`
/// lines saying why it stopped ([`Again`]).
pub fn unfinished_again(run: &Path, not_run: &[&str], w: &dyn Writer) -> Again {
    let Some(mut filing) = load(run) else {
        return Again::NoRecord;
    };
    if filing.finished.is_some() {
        return Again::Ended;
    }
    if filing.record == Record::Filed {
        return Again::FiledAlready;
    }
    let lost = file_stop(run, &mut filing, not_run, w);
    if filing.record == Record::Filed {
        Again::Landed(lost)
    } else {
        Again::Failed(lost)
    }
}
