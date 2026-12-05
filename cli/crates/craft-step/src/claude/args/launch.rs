//! The launch options a parent engine or a launcher passes beside the kind's own: the optional
//! pass (`optional`), the parent's name (`_via`), and the launcher's own recall (`_recalled`, with
//! why it may not have read the whole store, `_recallDegraded`).

use craft_store::js::{Js, JsStr, Obj};

use super::value::{flag, get, has_control, names, shown};

/// The launch options as the binary takes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Launch {
    /// `--optional`: `all`, lens names joined by commas, `""` for none.
    pub optional: String,
    /// The parent engine (`--nested`, `--via`), `""` for none.
    pub via: String,
    /// The launcher recalled the memory itself (`--no-recall`).
    pub recalled: bool,
    /// Why that recall may not have read the whole store (`--recall-degraded`), `""` for none.
    pub recall_degraded: String,
}

/// The launch options of `a`, or the first one refused, said bare (`<key>=<value> is not …`).
pub(super) fn read(a: &Obj) -> Result<Launch, String> {
    let optional = optional(get(a, "optional"))?;
    let via = via(get(a, "_via"))
        .ok_or_else(|| format!("_via={} is not an engine name", shown(a, "_via")))?;
    let recalled = flag(a, "_recalled", false)
        .ok_or_else(|| format!("_recalled={} is not true or false", shown(a, "_recalled")))?;
    let recall_degraded = degraded(a, recalled)?;
    Ok(Launch {
        optional,
        via,
        recalled,
        recall_degraded,
    })
}

/// The parent engine's name `v` gives, `""` when absent, `None` when it is no engine name.
#[must_use]
pub fn via(v: Option<&Js>) -> Option<String> {
    match v {
        None | Some(Js::Null) => Some(String::new()),
        Some(v) => v
            .as_str()
            .filter(|s| {
                s.chars().count() <= 64
                    && s.chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '-'))
            })
            .map(str::to_owned),
    }
}

/// The optional pass as `--optional` takes it.
fn optional(v: Option<&Js>) -> Result<String, String> {
    let none = matches!(v, None | Some(Js::Null | Js::Bool(false)))
        || v.and_then(Js::as_str)
            .is_some_and(|s| ["", "false", "none"].contains(&s));
    if none {
        return Ok(String::new());
    }
    let all = matches!(v, Some(Js::Bool(true)))
        || v.and_then(Js::as_str)
            .is_some_and(|s| s == "true" || s == "all");
    if all {
        return Ok("all".into());
    }
    match v.and_then(names) {
        Some(n) if !has_control(&n) => Ok(n.js_trim().to_owned()),
        _ => Err(format!(
            "optional={} is not true, all or a list of lens names",
            v.map_or_else(|| "undefined".into(), Js::compact)
        )),
    }
}

/// `_recallDegraded`: one non-blank line of text, taken only beside `_recalled=true`.
fn degraded(a: &Obj, recalled: bool) -> Result<String, String> {
    let v = match get(a, "_recallDegraded") {
        None | Some(Js::Null) => return Ok(String::new()),
        Some(v) => v,
    };
    let line = v
        .as_str()
        .filter(|s| !has_control(s) && !s.js_trim().is_empty())
        .ok_or_else(|| {
            format!(
                "_recallDegraded={} is not one non-blank line of text",
                v.compact()
            )
        })?;
    if !recalled {
        return Err("_recallDegraded is taken only beside _recalled=true".into());
    }
    Ok(line.js_trim().to_owned())
}
