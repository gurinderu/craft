//! The gate over a whole scope rather than a change, as the audit of a whole project runs it
//! (realm @nick/craft, nodes #588, #759): the same tools, run once over the tracked files each
//! profile took, every line of them counted as changed, so each tool diagnostic on any of their
//! lines is a seed. Every package holding one of those files is linted, with no cap on how many
//! (`gate/whole_rust.rs`): a lint the project forbids in any of them makes the track red, and one
//! no run selecting it finished clean leaves it unknown, named. A review's gate ([`super::run`]) reads only
//! the lines its change added and lints at most six packages.

use std::path::Path;

use serde_json::Value;

use super::check::Over;
use super::lines::Lines;
use super::{Gate, GateSetup, gated, over};

/// The gate of each track of `tracks` whose profile has one, over its files whole in `cwd` —
/// the whole project's when `project`, none of its paths given —; the tools' output kept under
/// `dir`. Returns it and its seed findings, each a round-0 finding of its profile.
#[must_use]
pub fn run_whole(
    cwd: &Path,
    (tracks, project): (&[crate::state::Track], bool),
    setup: &GateSetup,
    dir: &Path,
) -> (Gate, Vec<Value>) {
    let gated = gated(tracks);
    if gated.is_empty() {
        return (Gate::default(), Vec::new());
    }
    let files: Vec<String> = gated.iter().flat_map(|t| t.files.clone()).collect();
    let (gate, seeds) = over(
        cwd,
        (&gated, Over::Whole { project }),
        (&Lines::whole(&files), String::new()),
        setup,
        dir,
    );
    (gate, seeds.into_iter().map(whole_why).collect())
}

/// What a seed's `why` says of its place: a line of the scope judged whole, which no change added.
const CHANGED: &str = "on a line this change added or rewrote";

/// `seed` with its `why` saying where it is in a scope judged whole.
fn whole_why(mut seed: Value) -> Value {
    if let Some(why) = seed.get_mut("why")
        && let Some(text) = why.as_str()
    {
        *why = Value::String(text.replace(CHANGED, "in the code audited whole"));
    }
    seed
}
