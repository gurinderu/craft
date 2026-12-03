//! The stop mark `craft <kind> recover` leaves in the state of a run it ended stopped (realm
//! @nick/craft, node #731): the run's lock excludes only a submit already holding it, so a plain
//! submit of the lost step that takes the lock after the recovery let it go would go on past the
//! stop. Each kind keeps the mark in its own state, as `recoveredStop` (absent when unmarked, so a
//! state written before it reads as unmarked and an unmarked one keeps its shape); the recovery
//! sets it after its filing, in the state's own whole-or-nothing save, and every step that moves
//! the run on clears it in the save that commits that step. The stop the INCOMPLETE record names
//! is where the state stands without the mark ([`unmarked`]), so a recovery repeated on a marked
//! run files no second record of the same stop.

use std::borrow::Cow;
use std::path::Path;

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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{marked, unmarked};

    #[test]
    fn the_mark_comes_off_where_it_stands_and_nothing_else_does() {
        let pretty =
            |v: &serde_json::Value| format!("{}\n", serde_json::to_string_pretty(v).unwrap());
        let plain = pretty(&json!({"a": {"recoveredStop": true}, "b": 1}));
        assert_eq!(
            unmarked(plain.as_bytes()),
            plain.as_bytes(),
            "a nested one stays"
        );
        let last = plain.replace("  \"b\": 1\n}", "  \"b\": 1,\n  \"recoveredStop\": true\n}");
        assert_eq!(unmarked(last.as_bytes()), plain.as_bytes(), "{last}");
        let mid = plain.replace("  \"b\": 1", "  \"recoveredStop\": true,\n  \"b\": 1");
        assert_eq!(unmarked(mid.as_bytes()), plain.as_bytes(), "{mid}");
        assert_eq!(unmarked(b"\xff"), &b"\xff"[..]);
    }

    #[test]
    fn only_a_state_whose_mark_is_set_is_marked() {
        let d = tempfile::tempdir().unwrap();
        assert!(!marked(d.path()), "no state");
        let state = d.path().join("state.json");
        for (text, set) in [
            (r#"{"version": 1}"#, false),
            (r#"{"version": 1, "recoveredStop": false}"#, false),
            (r#"{"version": 1, "recoveredStop": true}"#, true),
            ("{", false),
        ] {
            std::fs::write(&state, text).unwrap();
            assert_eq!(marked(d.path()), set, "{text}");
        }
    }
}
