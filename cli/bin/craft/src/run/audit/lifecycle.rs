//! The audit's lifecycle around the shared loop (realm @nick/craft, nodes #588, #616).
use std::path::Path;

use serde_json::Value;

use crate::run::drive::{Driver, Running};
use crate::run::ending::{Answer, Ending};
use crate::run::protocol::{Lifecycle, Protocol};
use crate::run::stepped;

use super::ending;

/// The audit's lifecycle: a verdict and a report the session reads, never a review record filed
/// in its place.
pub(crate) struct Audit;

impl Lifecycle for Audit {
    const NAME: &'static str = "audit";
    const RECOVERS_RESUME: bool = true;

    fn terminal(step: &Value) -> bool {
        stepped::terminal(step)
    }

    fn hint(_run: &str, again: &str) -> String {
        stepped::hint(again)
    }

    fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer {
        ending::ended(d, ending, r)
    }

    fn recovered<P: Protocol>(
        d: &Driver<'_, P>,
        run: &Path,
        error: &str,
        r: &mut Running,
    ) -> Ending {
        stepped::recovered(
            d,
            run,
            error,
            &stepped::Recovery {
                refiles,
                leaves_work,
            },
            r,
        )
    }
}

/// A finished audit's `--resume` files again a record that did not land only when it left nothing
/// unread or unjudged; otherwise it opens a pass, which no recovery may do unasked.
fn refiles(status: &Value) -> bool {
    stepped::unfiled(status) && !leaves_work(status)
}

/// Whether a finished audit left files unread or findings unjudged, which a resume reads.
fn leaves_work(status: &Value) -> bool {
    status.get("unread").is_some() || status.get("unjudged").is_some()
}
