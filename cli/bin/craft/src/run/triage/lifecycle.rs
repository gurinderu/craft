//! Triage's lifecycle around the shared loop (realm @nick/craft, node #616).
use std::path::Path;

use craft_step::claude::lock::Held;
use serde_json::Value;

use crate::run::drive::{Driver, Running};
use crate::run::ending::{Answer, Ending};
use crate::run::protocol::{Lifecycle, Protocol};
use crate::run::stepped;

use super::ending;

/// Triage's lifecycle: a plan, never a review verdict or a substitute review record.
pub(crate) struct Triage;

impl Lifecycle for Triage {
    const NAME: &'static str = "triage";

    fn terminal(step: &Value) -> bool {
        stepped::terminal(step)
    }

    fn hint(_run: &str, again: &str) -> String {
        stepped::hint(again)
    }

    /// A triage done already, or done under a release whose memory judges this binary does not
    /// build (realm @nick/craft, node #987): its status ends it on its plan, filing nothing — a
    /// refiling the binary refuses is said beside the plan.
    fn answered_by_status(e: &anyhow::Error) -> bool {
        crate::run::untaken::as_cause::<craft_triage::TriageError>(e).is_some_and(|t| {
            matches!(
                t,
                craft_triage::TriageError::Done(_) | craft_triage::TriageError::OtherJudges(_)
            )
        })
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
                refiles: stepped::unfiled,
                // A finished triage has its plan: nothing is left for a resume to hand out.
                leaves_work: |_| false,
            },
            r,
        )
    }
}
