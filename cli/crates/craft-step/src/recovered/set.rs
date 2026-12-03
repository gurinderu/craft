//! The mark set in a kind's saved state: its member added to the state's bytes as they stand, the
//! exact inverse of [`super::unmarked`], whole or not at all.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use super::{MEMBER, Recovered};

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

/// The bytes of a kind's saved `state` with the mark set, naming `cause`: the exact inverse of
/// [`unmarked`], its member added as the last of the object and nothing else touched, so the stop
/// the state names is the same whatever binary wrote it; a state marked already is left as it is.
///
/// # Errors
/// When `state` is no pretty-printed JSON object, or holds a `recoveredStop` that is no mark.
pub fn with_mark<'a>(state: &'a [u8], cause: &str) -> Result<Cow<'a, [u8]>, &'static str> {
    let text = std::str::from_utf8(state).map_err(|_not_utf8| "it is not UTF-8")?;
    let members = serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(text)
        .map_err(|_no_object| "it is no JSON object")?;
    if let Some(held) = members.get("recoveredStop") {
        return match serde_json::from_value::<Recovered>(held.clone()) {
            Ok(m) if m.is_set() => Ok(Cow::Borrowed(state)),
            _ => Err("its recoveredStop is no mark"),
        };
    }
    let body = text.strip_suffix('\n').unwrap_or(text);
    let head = body
        .strip_suffix("\n}")
        .filter(|_| !members.is_empty())
        .ok_or("it is not pretty-printed as a kind saves it")?;
    let tail = if body.len() < text.len() { "\n" } else { "" };
    let named = serde_json::Value::String(cause.to_owned());
    Ok(Cow::Owned(
        format!("{head},{MEMBER}{named}\n}}{tail}").into_bytes(),
    ))
}

/// Sets the mark naming `cause` in the state in `dir` as its bytes stand ([`with_mark`]), whole
/// or not at all, as the kinds save it. A run that holds no state is left as it is: no submit goes
/// on from it.
///
/// # Errors
/// When the state cannot be read, marked or written.
pub fn mark(dir: &Path, cause: &str) -> Result<(), MarkError> {
    let path = dir.join("state.json");
    let state = match std::fs::read(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        read => read.map_err(|source| MarkError::Unreadable {
            path: path.clone(),
            source,
        })?,
    };
    let Cow::Owned(set) = with_mark(&state, cause).map_err(|why| MarkError::Unmarkable {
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
