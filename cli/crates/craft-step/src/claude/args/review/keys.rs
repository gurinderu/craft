//! Which arguments the review takes, the JS review's it refuses rather than ignores — a run told
//! to do what the binary does not do would report a review nobody asked for —, and the ones it
//! cannot honour together.

use craft_store::js::{Js, Obj};

use super::super::common::unknown_of;
use super::super::value::{get, string_of};

/// Every argument the review takes.
pub(super) const TAKEN: [&str; 24] = [
    "repo",
    "base",
    "depth",
    "craftBin",
    "craftRoot",
    "fresh",
    "delta",
    "fullEvery",
    "strict",
    "allLenses",
    "gate",
    "priorDecisions",
    "extraLenses",
    "unitScope",
    "path",
    "comment",
    "run",
    "optional",
    "_via",
    "_recalled",
    "_recallDegraded",
    "gateOnly",
    "gateFrom",
    "pr",
];

const UNIT_KNOB: &str = "the binary chooses unit mode's batches itself (unitScope=true)";
const RECALL_PART: &str = "the binary reads a launcher's recall only as records: pass them as priorDecisions, with _recalled=true";
const NARROW: &str = "the change is read from git: narrow it with path= or base=";

/// The JS review's arguments the review refuses, each with why.
const NOT_TAKEN: [(&str, &str); 13] = [
    (
        "languages",
        "each changed file goes to its profile (Rust, Nix, general); narrow with path=",
    ),
    ("deadlineMs", "the binary keeps no per-phase deadline table"),
    ("unitBatches", UNIT_KNOB),
    ("unitBatchBudget", UNIT_KNOB),
    ("unitAgentCeiling", UNIT_KNOB),
    ("costModel", UNIT_KNOB),
    ("files", NARROW),
    ("batch", NARROW),
    (
        "maxRetries",
        "the binary decides how often a task is asked again",
    ),
    ("_memory", RECALL_PART),
    ("_memoryParts", RECALL_PART),
    ("_externals", RECALL_PART),
    ("_knownExternals", RECALL_PART),
];

/// The arguments only a start reads: a resume (`run`) takes none.
const START_ONLY: [&str; 17] = [
    "base",
    "depth",
    "fresh",
    "delta",
    "fullEvery",
    "strict",
    "allLenses",
    "gate",
    "priorDecisions",
    "extraLenses",
    "unitScope",
    "path",
    "comment",
    "optional",
    "_recalled",
    "_recallDegraded",
    "gateFrom",
];

/// Why the arguments the review does not take are refused: each of the JS review's with its
/// reason, the rest as every engine refuses an unknown one.
pub(super) fn refused(a: &Obj) -> Option<String> {
    let mut named = Vec::new();
    let mut rest = Obj::new();
    for (k, v) in a.iter() {
        let key = k.to_utf8_lossy();
        match NOT_TAKEN.iter().find(|(n, _)| *n == key) {
            Some((n, why)) => named.push(format!("review cannot honour `{n}`: {why}.")),
            None => rest.set(k.clone(), v.clone()),
        }
    }
    let unknown = unknown_of(&rest, &TAKEN, "review")
        .or_else(|| (!named.is_empty()).then(|| "Nothing ran.".into()));
    named.extend(unknown);
    (!named.is_empty()).then(|| named.join(" "))
}

/// Why `a` gives options the review cannot honour together: start options beside `run`, other
/// options beside `gateOnly`, `gateFrom` beside `gate=false`, a `pr` that is no PR's number.
pub(super) fn fixed(a: &Obj) -> Option<String> {
    beside_run(a)
        .or_else(|| gate_only_beside(a))
        .or_else(|| gate_from_beside(a))
        .or_else(|| pr_beside(a))
}

/// `given` named as the refusals list them.
fn listed(given: &[&str]) -> String {
    given
        .iter()
        .map(|k| format!("`{k}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Start options beside `run` (present, even `null`): only `comment=true` is taken beside it.
fn beside_run(a: &Obj) -> Option<String> {
    if matches!(get(a, "run"), None | Some(Js::Null)) {
        return None;
    }
    let given: Vec<&str> = START_ONLY
        .iter()
        .copied()
        .filter(|k| a.has(*k) && !(*k == "comment" && get(a, k) == Some(&Js::Bool(true))))
        .collect();
    (!given.is_empty()).then(|| format!(
        "review cannot honour {} beside run=: a resumed run goes on with the options it was started with, fixed in its state (only comment=true is taken beside it, to publish a finished run's findings). Drop them to resume it, or start a new review to change them. Nothing ran.",
        listed(&given)
    ))
}

/// Any other review option, a run or a pull request beside `gateOnly=true`; a `gateOnly` that is
/// not true or false.
fn gate_only_beside(a: &Obj) -> Option<String> {
    match get(a, "gateOnly") {
        None | Some(Js::Bool(false)) => None,
        Some(Js::Bool(true)) => {
            let given: Vec<&str> = START_ONLY
                .iter()
                .copied()
                .filter(|k| *k != "base")
                .chain(["run", "pr"])
                .filter(|k| a.has(*k))
                .collect();
            (!given.is_empty()).then(|| format!(
                "review cannot honour {} beside gateOnly=true: the gate alone reads only the change against its base and runs no review. Nothing ran.",
                listed(&given)
            ))
        }
        Some(v) => Some(format!(
            "review: gateOnly={} is not true or false. Nothing ran.",
            v.compact()
        )),
    }
}

fn gate_from_beside(a: &Obj) -> Option<String> {
    let given = !matches!(get(a, "gateFrom"), None | Some(Js::Null));
    (given && get(a, "gate") == Some(&Js::Bool(false))).then(|| {
        "review cannot honour `gateFrom` beside gate=false: one takes the launching run's gate, the other asks for no gate. Nothing ran.".into()
    })
}

/// `pr` beside `run=` only with `comment=true`; and a PR's number.
fn pr_beside(a: &Obj) -> Option<String> {
    let v = get(a, "pr")?;
    let resumed = !matches!(get(a, "run"), None | Some(Js::Null));
    if resumed && get(a, "comment") != Some(&Js::Bool(true)) {
        return Some("review cannot honour `pr` beside run= without comment=true: pr= there names the pull request a finished run's findings are published on. Nothing ran.".into());
    }
    let text = if *v == Js::Null {
        String::new()
    } else {
        string_of(v)
    };
    (!is_pr_number(&text)).then(|| {
        format!(
            "review: pr={} is not a pull request number. Nothing ran.",
            v.compact()
        )
    })
}

/// One to ten digits, the first not zero.
pub(super) fn is_pr_number(s: &str) -> bool {
    (1..=10).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit()) && !s.starts_with('0')
}
