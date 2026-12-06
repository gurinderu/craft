//! The run's step lock as a recovery holds it.

use std::path::Path;

use anyhow::Result;
use craft_step::claude::lock::Held;

/// The run's step lock (`<run>/host-observed.lock`, realm @nick/craft, node #841), held by a submit
/// across its whole step, its record filing included: the recovery waits for a submit still
/// running on the lost step as a step does. Another process holding it past that wait is
/// [`crate::run::Busy`] — the recovery never ran, and its caller tries again as after a busy step —;
/// a lock that fails otherwise leaves the run's completion unknown, nothing read or filed (#731).
pub(super) fn hold(run: &Path) -> Result<Held> {
    craft_step::claude::lock::hold_within(run, crate::run::wait())
        .map_err(|e| crate::run::not_held(run, e))
}

/// Whether a lock not had (`e`) was held by another process past the wait: the recovery never
/// ran, and is answered busy rather than unknown.
pub(super) fn busy(e: &anyhow::Error) -> bool {
    e.is::<crate::run::Busy>()
}
