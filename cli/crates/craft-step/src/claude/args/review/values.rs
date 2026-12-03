//! Each value the review takes, checked and defaulted the one way, or the first refused, said bare
//! (`<key>=<value> is not …`); `review` wraps it.

use craft_store::js::{Js, JsStr, Obj};

use super::super::launch;
use super::super::value::{
    absolute, flag, get, has_control, json_of, names, nullish, shown, string_of,
};
use super::Options;
use super::keys::is_pr_number;

/// The options of `a`, or why one cannot be used.
pub(super) fn read(a: &Obj) -> Result<Options, String> {
    bad_path(a)?;
    let base = base(a)?;
    let depth = depth(a)?;
    let (fresh, delta, full_every) = rounds(a)?;
    let strict = bool_of(a, "strict", false)?;
    let all_lenses = bool_of(a, "allLenses", false)?;
    let gate = bool_of(a, "gate", true)?;
    let extra_lenses = extra_lenses(a)?;
    let unit_scope = bool_of(a, "unitScope", false)?;
    let path = path(a)?;
    let comment = bool_of(a, "comment", false)?;
    let launch = launch::read(a)?;
    let path_of = |k: &str| absolute(get(a, k)).unwrap_or_default().to_owned();
    Ok(Options {
        repo: path_of("repo"),
        base,
        depth,
        craft_bin: path_of("craftBin"),
        craft_root: path_of("craftRoot"),
        fresh,
        delta,
        full_every,
        strict,
        all_lenses,
        gate,
        prior_decisions: json_of(a, "priorDecisions"),
        extra_lenses,
        unit_scope,
        path,
        run: path_of("run"),
        pr: get(a, "pr")
            .map(string_of)
            .filter(|s| is_pr_number(s))
            .and_then(|s| s.parse().ok()),
        comment,
        launch,
        gate_only: get(a, "gateOnly") == Some(&Js::Bool(true)),
        gate_from: path_of("gateFrom"),
    })
}

/// The first path argument given (not `null`) that is no absolute path.
fn bad_path(a: &Obj) -> Result<(), String> {
    match ["repo", "craftBin", "craftRoot", "run", "gateFrom"]
        .into_iter()
        .find(|k| !nullish(a, k) && absolute(get(a, k)).is_none())
    {
        Some(k) => Err(format!("{k}={} is not an absolute path", shown(a, k))),
        None => Ok(()),
    }
}

/// The base ref, `""` when absent or empty; a ref name of an ASCII letter or digit and up to 199
/// more of letters, digits and `._/@^~-`.
fn base(a: &Obj) -> Result<String, String> {
    let v = match get(a, "base") {
        None | Some(Js::Null) => return Ok(String::new()),
        Some(v) => v,
    };
    let ok = v.as_str().filter(|s| {
        let mut chars = s.chars();
        s.is_empty()
            || (s.len() <= 200
                && chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
                && chars.all(|c| c.is_ascii_alphanumeric() || "._/@^~-".contains(c)))
    });
    ok.map(str::to_owned)
        .ok_or_else(|| format!("base={} is not a ref name", v.compact()))
}

/// `light` or `full`, `""` when absent, `null` or empty.
fn depth(a: &Obj) -> Result<String, String> {
    let named = match get(a, "depth") {
        None | Some(Js::Null) => return Ok(String::new()),
        Some(v) if v.as_str() == Some("") => return Ok(String::new()),
        Some(v) => string_of(v),
    };
    if named == "light" || named == "full" {
        Ok(named)
    } else {
        Err(format!("depth={} is not light or full", shown(a, "depth")))
    }
}

/// The round chain's arguments: a new chain, a delta round, a whole-diff round every N.
fn rounds(a: &Obj) -> Result<(bool, bool, Option<u32>), String> {
    for k in ["fresh", "delta"] {
        if flag(a, k, false).is_none() {
            return Err(format!("{k}={} is not true or false", shown(a, k)));
        }
    }
    let fresh = get(a, "fresh") == Some(&Js::Bool(true));
    let delta = get(a, "delta") == Some(&Js::Bool(true));
    let every = match get(a, "fullEvery") {
        None | Some(Js::Null) => None,
        Some(Js::Num(n)) => Some(rounds_every(*n).ok_or_else(|| every_refused(a))?),
        Some(_) => return Err(every_refused(a)),
    };
    Ok((fresh, delta, every))
}

/// A whole number of rounds a `u32` holds (`-0` is `0`).
fn rounds_every(n: f64) -> Option<u32> {
    let whole = n.fract() == 0.0 && n >= 0.0 && n <= f64::from(u32::MAX);
    whole.then(|| string_of(&Js::Num(n)).parse().ok()).flatten()
}

fn every_refused(a: &Obj) -> String {
    format!(
        "fullEvery={} is not a whole number of rounds",
        shown(a, "fullEvery")
    )
}

/// A boolean argument, `absent` when not given.
fn bool_of(a: &Obj, key: &str, absent: bool) -> Result<bool, String> {
    flag(a, key, absent).ok_or_else(|| format!("{key}={} is not true or false", shown(a, key)))
}

/// The consumer's agents to run as extra lenses, as `--extra-lenses` takes them: names joined by
/// commas, `off` for `false` or an empty list, `""` when absent.
fn extra_lenses(a: &Obj) -> Result<String, String> {
    let v = match get(a, "extraLenses") {
        None | Some(Js::Null) => return Ok(String::new()),
        Some(Js::Bool(false)) => return Ok("off".into()),
        Some(Js::Arr(items)) if items.is_empty() => return Ok("off".into()),
        Some(v) => v,
    };
    match names(v) {
        Some(n) if !has_control(&n) => {
            let n = n.js_trim();
            Ok(if n.is_empty() { "off" } else { n }.to_owned())
        }
        _ => Err(format!(
            "extraLenses={} is not a list of agent names",
            v.compact()
        )),
    }
}

/// The directory of the change to review, trimmed; `""` for the whole change.
fn path(a: &Obj) -> Result<String, String> {
    match get(a, "path") {
        None | Some(Js::Null) => Ok(String::new()),
        Some(v) => v
            .as_str()
            .filter(|s| !has_control(s))
            .map(|s| s.js_trim().to_owned())
            .ok_or_else(|| format!("path={} is not a path", v.compact())),
    }
}
