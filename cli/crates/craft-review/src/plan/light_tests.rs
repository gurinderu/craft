//! The light pass: the full plan of the same change less the whole-diff lenses it does not call
//! for, never more (realm @nick/craft, node #880).

use serde_json::json;

use super::{Plan, PlanInput, plan};
use crate::profile::Profile;

/// How a plan over `files` is asked for: the scout's picks, strict mode, a light pass.
#[derive(Clone, Copy)]
pub(super) struct Ask<'a> {
    pub(super) picks: &'a [&'a str],
    pub(super) strict: bool,
    pub(super) light: bool,
}

pub(super) const LIGHT: Ask<'static> = Ask {
    picks: &[],
    strict: false,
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
        metrics: false,
        optional: &[],
        embedded_sql: false,
        design: false,
        signals: Some(&[]),
        changed_lines: None,
        project: &crate::project::properties::NONE,
    })
}

pub(super) fn rust_tests() -> (Profile, Vec<String>) {
    (
        Profile::load("rust").unwrap(),
        vec!["tests/a.rs".to_owned()],
    )
}

mod cut;
mod subset;
