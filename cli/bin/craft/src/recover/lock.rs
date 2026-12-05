//! The run's step lock as a recovery holds it.

use std::path::Path;

use anyhow::{Context, Result};
use craft_step::claude::lock::Held;

/// The run's step lock (`<run>/host-observed.lock`, realm @nick/craft, node #841), held by a submit
/// across its whole step, its record filing included: the recovery waits for a submit still
/// running on the lost step as a note step does, and a lock not had within that wait leaves the
/// run's completion unknown — nothing read, nothing filed (#731).
pub(super) fn hold(run: &Path) -> Result<Held> {
    craft_step::claude::lock::hold(run)
        .with_context(|| format!("taking the run's lock in {}", run.display()))
}
