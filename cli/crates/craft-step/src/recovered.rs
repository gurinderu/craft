//! The stop mark `craft <kind> recover` leaves in the state of a run it ended stopped (realm
//! @nick/craft, node #731): the run's lock excludes only a submit already holding it, so a plain
//! submit of the lost step that takes the lock after the recovery let it go would go on past the
//! stop. Each kind keeps the mark in its own state, as `recoveredStop` (absent when unmarked, so a
//! state written before it reads as unmarked and an unmarked one keeps its shape), naming the cause
//! the recovery filed the stop for — `true`, a mark set before marks named one, is read as naming
//! none ([`Recovered`]); the recovery sets it before its filing, so a recovery that dies after
//! filing leaves no run unmarked, into the state's bytes as they stand ([`mark`]) and whole or not
//! at all, and every step that moves the run on clears it in the save that commits that step. The
//! stop the INCOMPLETE record names is where the state stands without the mark ([`unmarked`], the
//! exact inverse of [`with_mark`] whatever the mark names), so a recovery repeated on a marked run
//! files no second record of the same stop, whatever binary wrote the state.

use std::borrow::Cow;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The mark as a kind's state holds it: the cause the recovery filed the stop for, by the name
/// `craft <kind> unfinished --cause` gives it, or `true` as a mark set before marks named one left
/// it (`false` is no mark). Kept as it was read, so a kind's state saved again keeps its bytes.
///
/// Neither form moves a kind's `STATE_VERSION`, which refuses every state of another format: a
/// release before 0.63.0 knows no `recoveredStop` (the boolean was never released) and none refuses
/// a member it does not know, so it reads a marked state as it read it before, and a bump would
/// only refuse every run in flight. A release that knows the mark reads any cause as a string, so a
/// cause added later (`rate`, realm @nick/craft, node #921) neither moves the format nor is refused:
/// such a release still refuses a plain submit on the run and goes on by `--resume`, and a stop it
/// files again from a mark naming a cause it does not know it files as a lost step's, under the
/// same identity, so never twice. `true` is read for a build that set it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Recovered {
    Flag(bool),
    Cause(String),
}

impl Recovered {
    /// Whether it marks the run stopped.
    #[must_use]
    pub const fn is_set(&self) -> bool {
        !matches!(self, Self::Flag(false))
    }

    /// The cause it names; `None` for a mark that names none.
    #[must_use]
    pub fn cause(&self) -> Option<&str> {
        match self {
            Self::Cause(c) => Some(c),
            Self::Flag(_) => None,
        }
    }
}

/// Whether a kind's state field holds no mark: what it leaves out when it saves.
#[must_use]
pub fn unset(mark: &Option<Recovered>) -> bool {
    mark.as_ref().is_none_or(|m| !m.is_set())
}

/// The mark alone, read from a state of any kind.
#[derive(Deserialize)]
struct Mark {
    #[serde(default, rename = "recoveredStop")]
    recovered_stop: Option<Recovered>,
}

/// The mark the state in `dir` carries, `None` when it carries none. A state that cannot be read
/// carries none: the kind's own step, which reads the same file, refuses it.
#[must_use]
pub fn read(dir: &Path) -> Option<Recovered> {
    std::fs::read_to_string(dir.join("state.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Mark>(&text).ok())
        .and_then(|m| m.recovered_stop)
        .filter(Recovered::is_set)
}

/// Whether the state in `dir` carries the mark ([`read`]).
#[must_use]
pub fn marked(dir: &Path) -> bool {
    read(dir).is_some()
}

/// The mark's member as a kind's state, pretty-printed, holds it at its top level, up to its value.
const MEMBER: &str = "\n  \"recoveredStop\": ";

/// Whether `value`, as a pretty-printed state spells it, is a mark.
fn spells_a_mark(value: &str) -> bool {
    serde_json::from_str::<Recovered>(value).is_ok_and(|m| m.is_set())
}

/// The bytes of a kind's saved `state` as they were before the mark was set: the same state
/// saved unmarked, which writes no member for it — the member the last of the object or not,
/// whatever it names.
#[must_use]
pub fn unmarked(state: &[u8]) -> Cow<'_, [u8]> {
    let Ok(text) = std::str::from_utf8(state) else {
        return Cow::Borrowed(state);
    };
    // A top-level member is unique, and a nested one is indented deeper: the first is the mark.
    let Some((before, rest)) = text.split_once(MEMBER) else {
        return Cow::Borrowed(state);
    };
    let Some((value, after)) = rest.split_once('\n') else {
        return Cow::Borrowed(state);
    };
    let kept = match value.strip_suffix(',') {
        Some(v) if spells_a_mark(v) => before,
        None if spells_a_mark(value) && after.starts_with('}') => match before.strip_suffix(',') {
            Some(b) => b,
            None => return Cow::Borrowed(state),
        },
        _ => return Cow::Borrowed(state),
    };
    Cow::Owned(format!("{kept}\n{after}").into_bytes())
}

mod set;
pub use set::{MarkError, mark, with_mark};

#[cfg(test)]
mod tests;
