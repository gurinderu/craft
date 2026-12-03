//! The stop mark `craft <kind> recover` leaves in the state of a run it ended stopped (realm
//! @nick/craft, node #731): the run's lock excludes only a submit already holding it, so a plain
//! submit of the lost step that takes the lock after the recovery let it go would go on past the
//! stop. Each kind keeps the mark in its own state, as `recoveredStop` (absent when unmarked, so a
//! state written before it reads as unmarked and an unmarked one keeps its shape); the recovery
//! sets it before its filing, so a recovery that dies after filing leaves no run unmarked, into the
//! state's bytes as they stand ([`mark`]) and whole or not at all, and every step that moves the
//! run on clears it in the save that commits that step. The stop the INCOMPLETE record names is
//! where the state stands without the mark ([`unmarked`], the exact inverse of [`with_mark`]), so
//! a recovery repeated on a marked run files no second record of the same stop, whatever binary
//! wrote the state.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The mark alone, read from a state of any kind.
#[derive(Deserialize)]
struct Mark {
    #[serde(default, rename = "recoveredStop")]
    recovered_stop: bool,
}

/// Whether the state in `dir` carries the mark. A state that cannot be read carries none: the
/// kind's own step, which reads the same file, refuses it.
#[must_use]
pub fn marked(dir: &Path) -> bool {
    std::fs::read_to_string(dir.join("state.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Mark>(&text).ok())
        .is_some_and(|m| m.recovered_stop)
}

/// The mark as a kind's state, pretty-printed, holds it: a member of the top-level object, the last
/// one or not.
const LAST: &str = ",\n  \"recoveredStop\": true\n}";
const MID: &str = "\n  \"recoveredStop\": true,";

/// The bytes of a kind's saved `state` as they were before the mark was set: the same state
/// saved unmarked, which writes no member for it.
#[must_use]
pub fn unmarked(state: &[u8]) -> Cow<'_, [u8]> {
    let Ok(text) = std::str::from_utf8(state) else {
        return Cow::Borrowed(state);
    };
    [(LAST, "\n}"), (MID, "")]
        .into_iter()
        .find(|(mark, _)| text.contains(mark))
        .map_or(Cow::Borrowed(state), |(mark, left)| {
            Cow::Owned(text.replacen(mark, left, 1).into_bytes())
        })
}

/// Why a state could not be marked.
#[derive(Debug, thiserror::Error)]
pub enum MarkError {
    #[error("{path} cannot be read: {source}")]
    Unreadable {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path} cannot be marked: {why}")]
    Unmarkable { path: PathBuf, why: &'static str },
    #[error("{path} cannot be written: {source}")]
    Unwritable {
        path: PathBuf,
        source: std::io::Error,
    },
}

/// The bytes of a kind's saved `state` with the mark set: the exact inverse of [`unmarked`], its
/// member added as the last of the object and nothing else touched, so the stop the state names is
/// the same whatever binary wrote it; a state marked already is left as it is.
///
/// # Errors
/// When `state` is no pretty-printed JSON object, or holds a `recoveredStop` that is no mark.
pub fn with_mark(state: &[u8]) -> Result<Cow<'_, [u8]>, &'static str> {
    let text = std::str::from_utf8(state).map_err(|_not_utf8| "it is not UTF-8")?;
    let members = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(text)
        .map_err(|_no_object| "it is no JSON object")?;
    match members.get("recoveredStop") {
        Some(serde_json::Value::Bool(true)) => return Ok(Cow::Borrowed(state)),
        Some(_) => return Err("its recoveredStop is no mark"),
        None => {}
    }
    let body = text.strip_suffix('\n').unwrap_or(text);
    let head = body
        .strip_suffix("\n}")
        .filter(|_| !members.is_empty())
        .ok_or("it is not pretty-printed as a kind saves it")?;
    let tail = if body.len() < text.len() { "\n" } else { "" };
    Ok(Cow::Owned(format!("{head}{LAST}{tail}").into_bytes()))
}

/// Sets the mark in the state in `dir` as its bytes stand ([`with_mark`]), whole or not at all, as
/// the kinds save it. A run that holds no state is left as it is: no submit goes on from it.
///
/// # Errors
/// When the state cannot be read, marked or written.
pub fn mark(dir: &Path) -> Result<(), MarkError> {
    let path = dir.join("state.json");
    let state = match std::fs::read(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        read => read.map_err(|source| MarkError::Unreadable {
            path: path.clone(),
            source,
        })?,
    };
    let Cow::Owned(set) = with_mark(&state).map_err(|why| MarkError::Unmarkable {
        path: path.clone(),
        why,
    })?
    else {
        return Ok(());
    };
    let tmp = dir.join("state.json.tmp");
    std::fs::write(&tmp, set).map_err(|source| MarkError::Unwritable {
        path: tmp.clone(),
        source,
    })?;
    std::fs::rename(&tmp, &path).map_err(|source| MarkError::Unwritable { path, source })
}

#[cfg(test)]
mod tests;
