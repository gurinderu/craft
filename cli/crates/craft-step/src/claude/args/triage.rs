//! The arguments of the triage engine (`triage-findings`), read for `craft triage start`: a
//! source, the refs, the prior ledger and the launcher's records — which the start judges past
//! their form — and those every kind takes ([`super::common`]).

use craft_store::js::{Js, Obj};

use super::common::{self, COMMON_KEYS, Common, Table};
use super::value::{get, json_of, string_of};
use super::{Mode, Refusal};

/// The arguments only a start takes: a resumed run keeps its own.
const START_ONLY: [&str; 6] = [
    "pr",
    "report",
    "base",
    "prBase",
    "priorLedger",
    "priorDecisions",
];

/// The class of a list the start cannot read: one holding an unpaired surrogate.
const LIST_CLASS: &str = "an argument value triage cannot use was refused, nothing ran";

/// The triage's arguments, read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    pub common: Common,
    pub report: String,
    pub pr: String,
    pub base: String,
    pub pr_base: String,
    /// The JSON text the start reads for the prior ledger, `None` when none was given: a string as
    /// it stands, any other value as `JSON.stringify` writes it.
    pub prior_ledger: Option<String>,
    /// The JSON text of the launcher's records, as `prior_ledger`.
    pub prior_decisions: Option<String>,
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

/// Every argument the triage takes, as its reading of them refuses any other.
#[must_use]
pub fn taken() -> Vec<&'static str> {
    START_ONLY.iter().chain(&COMMON_KEYS).copied().collect()
}

/// The triage's arguments in `a`, or every refusal of them.
///
/// # Errors
/// Every argument refused, each with its class.
pub fn read(a: &Obj) -> Result<Options, Vec<Refusal>> {
    let keys = taken();
    let table = Table {
        engine: "triage-findings",
        keys: &keys,
        start_only: &START_ONLY,
    };
    // A list holding an unpaired surrogate is refused by name, never read with it replaced.
    let lists = ["priorLedger", "priorDecisions"]
        .into_iter()
        .filter_map(|k| json_of(a, k).err())
        .map(|why| Refusal::new(format!("{why}. Nothing ran."), LIST_CLASS))
        .collect();
    let common = common::read(a, &table, lists)?;
    Ok(Options {
        common,
        report: text(get(a, "report")),
        pr: text(get(a, "pr")),
        base: text(get(a, "base")),
        pr_base: text(get(a, "prBase")),
        prior_ledger: json_text(get(a, "priorLedger")),
        prior_decisions: json_text(get(a, "priorDecisions")),
    })
}

/// A text argument: `String(v)` when given (truthy), else `""`.
fn text(v: Option<&Js>) -> String {
    v.filter(|v| v.truthy()).map(string_of).unwrap_or_default()
}

/// The JSON text the start reads for a list argument, `None` when absent, `null` or `""`.
fn json_text(v: Option<&Js>) -> Option<String> {
    match v {
        None | Some(Js::Null) => None,
        Some(v @ Js::Str(_)) => Some(string_of(v)).filter(|s| !s.is_empty()),
        Some(v) => Some(v.compact()),
    }
}
