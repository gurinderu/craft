//! Which workflows must carry a `const CRAFT_VERSION = '…'` stamp, and whether it is the manifest's. The set is
//! derived, never listed: a workflow needs a stamp exactly when it files its own run record, which it does by calling
//! `logRun(…)` (integrations/shared/run-logging.mjs) — a list would let a new record-filing workflow ship exempt. A
//! missing stamp is a failure, not a skip; a stamped workflow that files nothing is still held to the manifest.

use std::sync::LazyLock;

use regex::Regex;

use crate::js;

/// `/(^|[^\w.])logRun\s*\(/m`: `[^\w.]` already holds every line break, so `^` is only the start.
static CALLS_LOG_RUN: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(&format!(r"(?:\A|[^A-Za-z0-9_.])logRun{}*\(", js::SPACE)));
/// `/^const CRAFT_VERSION = '([^']*)'/m`, a line start after any JavaScript line break.
static VERSION_STAMP: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(r"(?:\A|[\n\r\x{2028}\x{2029}])const CRAFT_VERSION = '([^']*)'"));

fn pattern(re: &'static LazyLock<Result<Regex, regex::Error>>) -> Result<&'static Regex, String> {
    re.as_ref().map_err(ToString::to_string)
}

/// Whether `src` calls `logRun`, so files a run record.
pub fn files_run_record(src: &str) -> Result<bool, String> {
    Ok(pattern(&CALLS_LOG_RUN)?.is_match(src))
}

/// The version `src` is stamped with.
pub fn version_stamp(src: &str) -> Result<Option<String>, String> {
    Ok(pattern(&VERSION_STAMP)?
        .captures(src)
        .and_then(|m| m.get(1))
        .map(|v| v.as_str().to_owned()))
}

/// What the stamps of `files` (`(name, src)`) say against the manifest's version.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Stamps {
    pub oks: Vec<String>,
    pub failures: Vec<String>,
    pub skipped: Vec<String>,
}

pub fn check(files: &[(String, String)], manifest_version: &str) -> Result<Stamps, String> {
    let mut out = Stamps::default();
    for (name, src) in files {
        let stamp = version_stamp(src)?;
        match stamp {
            None if !files_run_record(src)? => out.skipped.push(name.clone()),
            None => out.failures.push(format!("{name} :: files a run record but carries no CRAFT_VERSION stamp (expected `const CRAFT_VERSION = '{manifest_version}' // x-release-please-version`)")),
            Some(s) if s != manifest_version => out.failures.push(format!("{name} :: CRAFT_VERSION '{s}' != plugin.json version '{manifest_version}'")),
            Some(s) => out.oks.push(format!("{name} CRAFT_VERSION {s} matches the manifest")),
        }
    }
    Ok(out)
}
