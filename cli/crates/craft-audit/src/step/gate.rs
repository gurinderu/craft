//! The mechanical gate an audit's start runs once over the whole scope, before any lens (realm
//! @nick/craft, nodes #759, #750): each profile the scout gave files that has one — today Rust's
//! and Nix's — through the review's own gate ([`craft_review::gate::run_whole`]), every line of
//! its files counted as changed. A red track blocks the audit and no lens runs; its tool seeds
//! otherwise join the pool before any lens's finding. A start told to run none (`--no-gate`)
//! names it as skipped when a gated profile took part. A resume never runs it again: what the
//! start found is kept in the state; so a start a stop cut short during the gate opens no lens
//! pass and no resume goes on with it. The gate runs `--locked` where a lockfile is: the audit
//! reads the checkout as it stands and rewrites none of its tracked files.

use std::path::Path;
use std::time::Duration;

use craft_review::gate::{Gate, GateSetup};
use craft_review::state::Track;

use crate::batch::Batch;
use crate::state::AuditState;

/// How long an audit's gate may run, larger than a review's: it lints every package of its scope.
pub const GATE_BUDGET: Duration = Duration::from_mins(15);

/// The scout's parts as the gate's tracks: each profile with every file it took.
fn tracks(s: &AuditState) -> Vec<Track> {
    s.scout
        .parts
        .iter()
        .map(|p| {
            Track::new(
                &p.profile,
                p.batches.iter().flat_map(Batch::paths).collect(),
            )
        })
        .collect()
}

/// The directory the run is scoped to, as a review's `--path` scopes its gate: the one path the
/// audit was given; none for more than one, or the whole project.
fn scope(paths: &[String]) -> Option<String> {
    match paths {
        [one] => Some(one.trim_end_matches('/').to_owned()),
        _ => None,
    }
}

/// Runs the gate `setup` asks for over `s` in its run directory `dir`, or names it skipped when
/// none is asked and a gated profile took part; keeps its seeds unless it was red.
pub(super) fn gate(s: &mut AuditState, setup: Option<&GateSetup>, dir: &Path) {
    let tracks = tracks(s);
    let Some(setup) = setup else {
        if tracks
            .iter()
            .any(|t| craft_review::gate::gated_profile(&t.profile))
        {
            s.gate = Gate::not_asked_whole();
        }
        return;
    };
    let setup = GateSetup {
        scope: scope(&s.args.paths),
        locked: true,
        ..setup.clone()
    };
    let project = s.args.paths.is_empty();
    let (gate, seeds) = craft_review::gate::run_whole(&s.cwd, (&tracks, project), &setup, dir);
    s.gate_cut = setup.cancel.is_cancelled();
    // A red gate ends the audit before any lens: its seeds are no one's to read.
    if gate.exit().is_none() {
        s.seeds = seeds;
    }
    s.gate = gate;
}

#[cfg(test)]
mod tests;
