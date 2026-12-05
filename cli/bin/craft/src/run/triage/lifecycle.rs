//! Triage's lifecycle around the shared loop (realm @nick/craft, node #616).
use std::path::Path;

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

    /// A state of another format. A triage done already is answered by its status, which ends
    /// it on its plan, filing nothing.
    fn declines(e: &anyhow::Error) -> bool {
        use craft_triage::TriageError;
        e.downcast_ref::<TriageError>().is_some_and(|t| {
            matches!(
                t,
                TriageError::State(craft_triage::state::StateError::Version { .. })
            )
        })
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
                refiles: stepped::unfiled,
                // A finished triage has its plan: nothing is left for a resume to hand out.
                leaves_work: |_| false,
            },
            r,
        )
    }
}
