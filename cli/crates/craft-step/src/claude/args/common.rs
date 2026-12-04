//! What every kind that ends in files the session reads — the triage, the audit — takes beside its
//! own arguments: the repository (`repo`), the binary (`craftBin`), the plugin root (`craftRoot`)
//! and a run to resume (`run`); and the refusals each makes: an argument it does not take, a start
//! option beside `run=`, a `repo` or a path no agent can quote. Every refusal is said at once, so a
//! caller fixing one does not meet the next on the re-launch.

use craft_store::js::{Js, JsStr, Obj};

use super::value::{absolute, get, has_control, nullish, shown, truthy};
use super::{REPO_CLASS, Refusal, UNKNOWN_CLASS};

/// The arguments every kind takes beside its own, in the order a refusal lists them.
pub(super) const COMMON_KEYS: [&str; 4] = ["craftRoot", "craftBin", "repo", "run"];

/// Why a path argument cannot be quoted to an agent.
const PATH_CLASS: &str =
    "a path argument refused — not an absolute path an agent can quote, nothing ran";
/// Why start options beside `run=` were refused.
const BESIDE_RUN_CLASS: &str = "start options beside run= were refused, nothing ran";

/// The arguments every kind takes, read: `""` for each one not given.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Common {
    pub repo: String,
    pub craft_bin: String,
    pub craft_root: String,
    pub run: String,
}

/// One kind's table: its Workflow's name, every argument it takes and those only a start takes.
pub(super) struct Table<'a> {
    pub engine: &'a str,
    pub keys: &'a [&'a str],
    pub start_only: &'a [&'a str],
}

/// The common arguments of `a`, or every refusal: the unknown ones, the start options beside
/// `run=`, the kind's own (`extra`), then `repo`, `craftBin`, `craftRoot` and `run`.
pub(super) fn read(a: &Obj, t: &Table<'_>, extra: Vec<Refusal>) -> Result<Common, Vec<Refusal>> {
    let mut refused: Vec<Refusal> = [unknown(a, t), beside_run(a, t)]
        .into_iter()
        .flatten()
        .chain(extra)
        .collect();
    let repo = repo(get(a, "repo")).unwrap_or_else(|r| {
        refused.push(r);
        String::new()
    });
    let mut path = |key: &str| {
        path_arg(a, key).unwrap_or_else(|r| {
            refused.push(r);
            String::new()
        })
    };
    let (craft_bin, craft_root, run) = (path("craftBin"), path("craftRoot"), path("run"));
    if refused.is_empty() {
        Ok(Common {
            repo,
            craft_bin,
            craft_root,
            run,
        })
    } else {
        Err(refused)
    }
}

/// The refusal of every argument outside `keys`, in the order they were given.
pub(super) fn unknown_of(a: &Obj, keys: &[&str], engine: &str) -> Option<String> {
    let unknown: Vec<String> = a
        .iter()
        .map(|(k, _)| k.to_utf8_lossy())
        .filter(|k| !keys.contains(&k.as_str()))
        .collect();
    (!unknown.is_empty()).then(|| {
        let named: Vec<String> = unknown.iter().map(|k| format!("`{}`", escaped(k))).collect();
        format!(
            "{engine} cannot honour {}: not an argument it takes (it takes {}). Nothing ran — re-launch without {}.",
            named.join(", "),
            keys.join(", "),
            if unknown.len() > 1 { "them" } else { "it" }
        )
    })
}

/// A name the caller gave, as a refusal shows it: each character but printable ASCII — and the
/// backtick and backslash that frame and escape it — as JSON's `\uXXXX` of its UTF-16 units, so
/// a name holding an invisible or reordering character never reads as one the engine takes.
fn escaped(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if (c == ' ' || c.is_ascii_graphic()) && c != '`' && c != '\\' {
            out.push(c);
        } else {
            for unit in c.encode_utf16(&mut [0; 2]) {
                out.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    out
}

fn unknown(a: &Obj, t: &Table<'_>) -> Option<Refusal> {
    unknown_of(a, t.keys, t.engine).map(|why| Refusal::new(why, UNKNOWN_CLASS))
}

/// Start options cannot change a saved run: each one given (not `null`) beside a `run=`.
fn beside_run(a: &Obj, t: &Table<'_>) -> Option<Refusal> {
    if !truthy(a, "run") {
        return None;
    }
    let given: Vec<String> = t
        .start_only
        .iter()
        .filter(|k| !nullish(a, k))
        .map(|k| format!("`{}`", escaped(k)))
        .collect();
    (!given.is_empty()).then(|| Refusal::new(
        format!(
            "{} cannot honour {} beside run=: a resumed run keeps its start options. Drop them to resume it, or start a new run to change them. Nothing ran.",
            t.engine,
            given.join(", ")
        ),
        BESIDE_RUN_CLASS,
    ))
}

/// A path argument: `""` when not given (falsy), the path when absolute, else its refusal.
fn path_arg(a: &Obj, key: &str) -> Result<String, Refusal> {
    if !truthy(a, key) {
        return Ok(String::new());
    }
    absolute(get(a, key)).map(str::to_owned).ok_or_else(|| {
        Refusal::new(
            format!(
                "{key}={} refused: not an absolute path. Nothing ran.",
                shown(a, key)
            ),
            PATH_CLASS,
        )
    })
}

/// The repository the run targets, `""` when none was given (absent, `""`, `null`, `false`), or
/// the refusal of a value no agent could `cd` to.
fn repo(v: Option<&Js>) -> Result<String, Refusal> {
    let v = match v {
        None | Some(Js::Null | Js::Bool(false)) => return Ok(String::new()),
        Some(v) if v.as_str() == Some("") => return Ok(String::new()),
        Some(v) => v,
    };
    let why = match v.as_str() {
        None => "it is not a path",
        Some(s) if s.js_trim().is_empty() => "it is blank",
        Some(s) if has_control(s) => "it holds a control character",
        Some(s) if !super::value::rooted(s) => "repo= must be an absolute path",
        Some(s) => return Ok(s.to_owned()),
    };
    Err(Refusal::new(
        format!(
            "repo={} refused: {why}. Nothing ran — pass the absolute path of the repository's checkout, or leave it out to work in the session's own checkout.",
            v.compact()
        ),
        REPO_CLASS,
    ))
}
