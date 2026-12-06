//! The audit's lifecycle around the shared loop (realm @nick/craft, nodes #588, #616).
use std::path::Path;

use craft_step::claude::lock::Held;
use serde_json::Value;

use crate::run::drive::{Driver, Running};
use crate::run::ending::{Answer, Ending};
use crate::run::protocol::{Lifecycle, Protocol};
use crate::run::stepped;

use super::ending;
use super::outcome::leaves_work;

/// The audit's lifecycle: a verdict and a report the session reads, never a review record filed
/// in its place.
pub(crate) struct Audit;

impl Lifecycle for Audit {
    const NAME: &'static str = "audit";

    fn terminal(step: &Value) -> bool {
        stepped::terminal(step)
    }

    fn hint(_run: &str, again: &str) -> String {
        stepped::hint(again)
    }

    /// An audit done already, or ended on its red gate: its status ends it on its pass, filing
    /// nothing.
    fn answered_by_status(e: &anyhow::Error) -> bool {
        use craft_audit::AuditError;
        crate::run::untaken::as_cause::<AuditError>(e)
            .is_some_and(|a| matches!(a, AuditError::Done(_) | AuditError::GateRed(_)))
    }

    fn ended<P: Protocol>(d: &Driver<'_, P>, ending: Ending, r: &mut Running) -> Answer {
        ending::ended(d, ending, r)
    }

    fn recovered<P: Protocol>(
        d: &Driver<'_, P>,
        run: &Path,
        (error, held): (&str, Option<Held>),
        r: &mut Running,
    ) -> Ending {
        stepped::recovered(
            d,
            run,
            (error, held),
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
pub(crate) fn refiles(status: &Value) -> bool {
    stepped::unfiled(status) && !leaves_work(status)
}
