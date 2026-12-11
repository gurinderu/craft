//! The arguments of the audit engine (`audit`), read for `craft audit start`: the paths to audit,
//! the bytes one lens agent reads and the lens agents a pass buys — which the start judges past
//! their form —, whether the gate and the dimensions run, the launcher's records and recall, and
//! those every kind takes ([`super::common`]).

use craft_store::js::{Js, JsStr, Obj};

use super::common::{self, COMMON_KEYS, Common, Table};
use super::launch::{self, Launch};
use super::value::{flag, get, has_control, json_of, nullish, shown};
use super::{Mode, Refusal};

/// The arguments only a start takes: a resumed run keeps its own, its gate included.
const START_ONLY: [&str; 8] = [
    "path",
    "batchBytes",
    "lensAgents",
    "gate",
    "dimensions",
    "priorDecisions",
    "_recalled",
    "_recallDegraded",
];

const PATH_CLASS: &str = "`path` refused — not a path an agent can quote, nothing ran";
const BUDGET_CLASS: &str = "a budget argument refused — not a positive whole number, nothing ran";
const MEMORY_CLASS: &str = "a memory argument refused — nothing ran";

/// The audit's arguments, read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    pub common: Common,
    /// Each path as given; empty for the whole project.
    pub paths: Vec<String>,
    pub batch_bytes: Option<u64>,
    pub lens_agents: Option<u64>,
    pub gate: bool,
    pub dimensions: bool,
    /// The launcher's records, as given.
    pub prior_decisions: Option<serde_json::Value>,
    pub launch: Launch,
}

impl Options {
    #[must_use]
    pub fn mode(&self) -> Mode {
        if self.common.run.is_empty() {
            Mode::Start
        } else {
            Mode::Resume
        }
    }
}

/// Every argument the audit takes, as its reading of them refuses any other.
#[must_use]
pub fn taken() -> Vec<&'static str> {
    START_ONLY.iter().chain(&COMMON_KEYS).copied().collect()
}

/// The audit's arguments in `a`, or every refusal of them.
///
/// # Errors
/// Every argument refused, each with its class.
pub fn read(a: &Obj) -> Result<Options, Vec<Refusal>> {
    let keys = taken();
    let table = Table {
        engine: "audit",
        keys: &keys,
        start_only: &START_ONLY,
    };
    let paths = paths(a);
    let batch_bytes = budget(a, "batchBytes");
    let lens_agents = budget(a, "lensAgents");
    let gate = switch(a, "gate");
    let dimensions = switch(a, "dimensions");
    let launch = launch::read(a).map_err(|why| Refusal::new(why, MEMORY_CLASS));
    let prior_decisions = json_of(a, "priorDecisions")
        .map_err(|why| Refusal::new(format!("{why}. Nothing ran."), MEMORY_CLASS));
    let extra = [
        paths.as_ref().err(),
        batch_bytes.as_ref().err(),
        lens_agents.as_ref().err(),
        gate.as_ref().err(),
        dimensions.as_ref().err(),
        launch.as_ref().err(),
        prior_decisions.as_ref().err(),
    ]
    .into_iter()
    .flatten()
    .cloned()
    .collect();
    let common = common::read(a, &table, extra)?;
    // Every part read: common::read refused whatever one of them refused.
    let (
        Ok(paths),
        Ok(batch_bytes),
        Ok(lens_agents),
        Ok(gate),
        Ok(dimensions),
        Ok(launch),
        Ok(prior_decisions),
    ) = (
        paths,
        batch_bytes,
        lens_agents,
        gate,
        dimensions,
        launch,
        prior_decisions,
    )
    else {
        return Err(Vec::new());
    };
    Ok(Options {
        common,
        paths,
        batch_bytes,
        lens_agents,
        gate,
        dimensions,
        prior_decisions,
        launch,
    })
}

/// The paths given, one or a list, each as it stands; none when absent or `null`. A path given
/// empty — `""`, blank, an empty list — is refused: whoever passed it meant a part.
fn paths(a: &Obj) -> Result<Vec<String>, Refusal> {
    let given: Vec<&Js> = match get(a, "path") {
        None | Some(Js::Null) => return Ok(Vec::new()),
        Some(Js::Arr(items)) => items.iter().collect(),
        Some(v) => vec![v],
    };
    let paths: Option<Vec<String>> = given.into_iter().map(one_path).collect();
    match paths {
        Some(p) if !p.is_empty() => Ok(p),
        _ => Err(Refusal::new(
            format!(
                "path={} refused: each path must be a non-blank string with no control character. Nothing ran.",
                shown(a, "path")
            ),
            PATH_CLASS,
        )),
    }
}

/// A path as given, when it is one an agent can quote: a finite number read as its text.
fn one_path(v: &Js) -> Option<String> {
    let text = match v {
        Js::Num(n) if n.is_finite() => super::value::string_of(v),
        Js::Str(_) => v.as_str()?.to_owned(),
        Js::Null | Js::Bool(_) | Js::Num(_) | Js::Arr(_) | Js::Obj(_) => return None,
    };
    (!text.js_trim().is_empty() && !has_control(&text)).then_some(text)
}

/// A budget, `None` when absent or `null`; else a positive whole number of at most 16 digits.
fn budget(a: &Obj, key: &str) -> Result<Option<u64>, Refusal> {
    if nullish(a, key) {
        return Ok(None);
    }
    let text = match get(a, key) {
        Some(v @ (Js::Num(_) | Js::Str(_))) => super::value::string_of(v),
        _ => String::new(),
    };
    let text = text.js_trim();
    let digits = (1..=16).contains(&text.len())
        && text.bytes().all(|b| b.is_ascii_digit())
        && !text.starts_with('0');
    digits
        .then(|| text.parse().ok())
        .flatten()
        .map(Some)
        .ok_or_else(|| {
            Refusal::new(
                format!(
                    "{key}={} refused: not a positive whole number. Nothing ran.",
                    shown(a, key)
                ),
                BUDGET_CLASS,
            )
        })
}

/// Whether a switch is on: on when absent or `null`; anything but a boolean is refused.
fn switch(a: &Obj, key: &str) -> Result<bool, Refusal> {
    flag(a, key, true).ok_or_else(|| {
        Refusal::new(
            format!(
                "{key}={} refused: not true or false. Nothing ran.",
                shown(a, key)
            ),
            &format!("`{key}` refused — not true or false, nothing ran"),
        )
    })
}
