//! An engine argument as JavaScript read it: present or `null` (`v == null`), its text when it is a
//! string, an absolute path an agent can quote, and `JSON.stringify` of the value a refusal names.

use craft_store::js::{Js, Obj};

/// The argument `key` of `a`, `None` when absent.
pub(super) fn get<'a>(a: &'a Obj, key: &str) -> Option<&'a Js> {
    a.get(key)
}

/// `a[key] == null`: absent, or `null`.
pub(super) fn nullish(a: &Obj, key: &str) -> bool {
    matches!(get(a, key), None | Some(Js::Null))
}

/// `a[key]` is truthy.
pub(super) fn truthy(a: &Obj, key: &str) -> bool {
    get(a, key).is_some_and(Js::truthy)
}

/// `JSON.stringify(a[key])`; `undefined` when absent, as a template literal spells it.
pub(super) fn shown(a: &Obj, key: &str) -> String {
    get(a, key).map_or_else(|| "undefined".into(), Js::compact)
}

/// Whether `s` holds a control character (below U+0020, or U+007F).
pub(super) fn has_control(s: &str) -> bool {
    s.chars().any(|c| c < ' ' || c == '\u{7f}')
}

/// Whether `s` starts as an absolute path: `/`, or a drive letter with its separator.
pub(super) fn rooted(s: &str) -> bool {
    let b = s.as_bytes();
    s.starts_with('/')
        || matches!(b, [d, b':', sep, ..] if d.is_ascii_alphabetic() && (*sep == b'\\' || *sep == b'/'))
}

/// `v` when it is an absolute path an agent can quote, else `None`.
pub(super) fn absolute(v: Option<&Js>) -> Option<&str> {
    v.and_then(Js::as_str)
        .filter(|s| rooted(s) && !has_control(s))
}

/// `a[key]` as a boolean: `absent` when absent or `null`, `None` when it is no boolean.
pub(super) fn flag(a: &Obj, key: &str, absent: bool) -> Option<bool> {
    match get(a, key) {
        None | Some(Js::Null) => Some(absent),
        Some(Js::Bool(b)) => Some(*b),
        Some(_) => None,
    }
}

/// `String(a[key])`, as UTF-8 (an unpaired surrogate replaced).
pub(super) fn string_of(v: &Js) -> String {
    v.to_js_text().to_utf8_lossy()
}

/// A list of strings joined by commas, a string as it stands; `None` for any other value.
pub(super) fn names(v: &Js) -> Option<String> {
    match v {
        Js::Str(_) => v.as_str().map(str::to_owned),
        Js::Arr(items) => items
            .iter()
            .map(Js::as_str)
            .collect::<Option<Vec<_>>>()
            .map(|n| n.join(",")),
        Js::Null | Js::Bool(_) | Js::Num(_) | Js::Obj(_) => None,
    }
}

/// `a[key]` as the JSON value the binary reads, `None` when absent or `null`; or why it cannot be
/// read: it holds an unpaired surrogate, which no JSON reader past JavaScript keeps — refused
/// rather than dropped, so a launcher's records are never lost unsaid.
pub(super) fn json_of(a: &Obj, key: &str) -> Result<Option<serde_json::Value>, String> {
    let Some(v) = get(a, key).filter(|v| **v != Js::Null) else {
        return Ok(None);
    };
    serde_json::Value::try_from(v).map(Some).map_err(|_unpaired| {
        format!(
            "{key} refused: it holds an unpaired surrogate (half of a UTF-16 pair alone), which no JSON reader past JavaScript keeps"
        )
    })
}
