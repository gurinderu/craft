//! The light pass's fallback, decided once its plan has had its last say: a light plan left with
//! nothing chosen for the change itself — every lens an always one the scout did not pick, or strict
//! mode's own maintainability — takes the scoped roster, filtered as the plan was.

use serde_json::json;

use super::{Plan, PlanInput, plan};
use crate::profile::Profile;

/// How a light pass over `files` is asked for: the scout's picks, strict mode, a code-metrics
/// index and the optional lenses bought.
pub(super) struct Ask<'a> {
    pub(super) picks: &'a [&'a str],
    pub(super) strict: bool,
    pub(super) metrics: bool,
    pub(super) optional: &'a [String],
    pub(super) light: bool,
}

pub(super) const LIGHT: Ask<'static> = Ask {
    picks: &[],
    strict: false,
    metrics: false,
    optional: &[],
    light: true,
};

pub(super) fn planned(p: &Profile, files: &[String], ask: &Ask<'_>) -> Plan {
    let scout = json!({"sizeBucket": "small", "lenses": ask.picks, "securitySensitive": false});
    plan(PlanInput {
        profile: p,
        scout: Some(&scout),
        changed_files: files,
        profile_files: files,
        read_paths: files,
        spec: "feat: x",
        light: ask.light,
        strict: ask.strict,
        metrics: ask.metrics,
        optional: ask.optional,
        embedded_sql: false,
        design: false,
        signals: Some(&[]),
        changed_lines: None,
        project: &crate::project::properties::NONE,
    })
}

pub(super) fn has(got: &Plan, l: &str) -> bool {
    got.lenses.iter().any(|x| x == l)
}

pub(super) fn rust_tests() -> (Profile, Vec<String>) {
    (
        Profile::load("rust").unwrap(),
        vec!["tests/a.rs".to_owned()],
    )
}

mod chosen;
mod filtered;
