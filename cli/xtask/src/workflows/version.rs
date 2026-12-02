//! Every shipped engine carries a `const CRAFT_VERSION = '…'` stamp, and it is the manifest's. Every engine drives the
//! craft binary, which files the run's records under that version, so none is exempt and no detection decides which
//! must: a missing stamp is a failure, never a skip.

use std::sync::LazyLock;

use regex::Regex;

/// `/^const CRAFT_VERSION = '([^']*)'/m`, a line start after any JavaScript line break.
static VERSION_STAMP: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(r"(?:\A|[\n\r\x{2028}\x{2029}])const CRAFT_VERSION = '([^']*)'"));

fn pattern(re: &'static LazyLock<Result<Regex, regex::Error>>) -> Result<&'static Regex, String> {
    re.as_ref().map_err(ToString::to_string)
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
}

pub fn check(files: &[(String, String)], manifest_version: &str) -> Result<Stamps, String> {
    let mut out = Stamps::default();
    for (name, src) in files {
        let stamp = version_stamp(src)?;
        match stamp {
            None => out.failures.push(format!("{name} :: carries no CRAFT_VERSION stamp, which every shipped engine must (expected `const CRAFT_VERSION = '{manifest_version}' // x-release-please-version`)")),
            Some(s) if s != manifest_version => out.failures.push(format!("{name} :: CRAFT_VERSION '{s}' != plugin.json version '{manifest_version}'")),
            Some(s) => out.oks.push(format!("{name} CRAFT_VERSION {s} matches the manifest")),
        }
    }
    Ok(out)
}
