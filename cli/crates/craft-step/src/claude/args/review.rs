//! The arguments of the review engine (`review`), read for `craft review start | submit | comment
//! | gate`: the arguments it does not take (the JS review's own among them, each with why), start
//! options beside `run=` or `gateOnly`, then the first value it cannot use. One refusal, the
//! first, as the review always said it.

mod keys;
mod values;

use craft_store::js::Obj;

use super::launch::Launch;
use super::{Mode, REPO_CLASS, Refusal, UNKNOWN_CLASS};

/// The class a value the review cannot use files.
pub const VALUE_CLASS: &str = "an argument value review cannot use was refused, nothing ran";

/// The review's arguments, read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Options {
    /// The repository (`--cwd`), `""` for the session's checkout.
    pub repo: String,
    /// The base ref, `""` for the binary's default.
    pub base: String,
    /// `light` or `full`, `""` for the binary's default.
    pub depth: String,
    pub craft_bin: String,
    pub craft_root: String,
    pub fresh: bool,
    pub delta: bool,
    pub full_every: Option<u32>,
    pub strict: bool,
    pub all_lenses: bool,
    pub gate: bool,
    pub prior_decisions: Option<serde_json::Value>,
    /// `--extra-lenses`, `""` when not given.
    pub extra_lenses: String,
    pub unit_scope: bool,
    /// `--path`, trimmed; `""` for the whole change.
    pub path: String,
    /// The run to resume or publish, `""` to start one.
    pub run: String,
    /// The pull request, `None` when not named.
    pub pr: Option<u64>,
    pub comment: bool,
    pub launch: Launch,
    pub gate_only: bool,
    pub gate_from: String,
}

impl Options {
    #[must_use]
    pub fn mode(&self) -> Mode {
        match (self.gate_only, self.run.is_empty(), self.comment) {
            (true, _, _) => Mode::Gate,
            (false, true, _) => Mode::Start,
            (false, false, true) => Mode::Comment,
            (false, false, false) => Mode::Resume,
        }
    }
}

/// Every argument the review takes, as its reading of them refuses any other.
#[must_use]
pub fn taken() -> Vec<&'static str> {
    keys::TAKEN.to_vec()
}

/// The review's arguments in `a`, or the first refusal of them.
///
/// # Errors
/// The first argument refused, with its class.
pub fn read(a: &Obj) -> Result<Options, Refusal> {
    if let Some(why) = keys::refused(a) {
        return Err(Refusal::new(why, UNKNOWN_CLASS));
    }
    if let Some(why) = keys::fixed(a) {
        return Err(Refusal::new(why, VALUE_CLASS));
    }
    values::read(a).map_err(|why| {
        let class = if why.starts_with("repo=") {
            REPO_CLASS
        } else {
            VALUE_CLASS
        };
        Refusal::new(format!("review: {why}. Nothing ran."), class)
    })
}
