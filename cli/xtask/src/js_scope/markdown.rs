//! What the Markdown a host hands its model tells it to run: the shared scripts that root `check-js-scope`'s walk,
//! and any other script name under `integrations/` `script_names` reads there, which no host may be told to run.
//! A name is read from `integrations/` to the first whitespace, quote, backtick, parenthesis, bracket or angle
//! bracket: a name holding one of those is read only up to it, and passes when that part ends in no script extension.

use std::collections::BTreeSet;
use std::path::Path;

use regex::Regex;

use super::policy::PI_SKILLS;

/// Whether `rel` is Markdown a host hands its model: what the OpenCode package and Claude Code ship, and pi's skills.
fn declares(rel: &str) -> bool {
    crate::materialize::host_markdown(rel)
        || rel
            .strip_prefix(PI_SKILLS)
            .is_some_and(|r| r.starts_with('/'))
}

/// Each `(markdown, script)` pair where a tracked Markdown file of a host (`files`, under `root`) names a shared script
/// to run: the host runs that script, so it is a root of the walk.
pub fn named_by_markdown<'f>(
    root: &Path,
    files: impl IntoIterator<Item = &'f str>,
) -> Result<Vec<(String, String)>, String> {
    let mut pairs = Vec::new();
    for md in files.into_iter().filter(|f| declares(f)) {
        let md = md.to_owned();
        for script in crate::materialize::scripts_named(root, std::slice::from_ref(&md))? {
            pairs.push((md.clone(), script));
        }
    }
    Ok(pairs)
}

/// Whether `c` ends a name in prose: whitespace, a quote, a backtick, a parenthesis, a bracket or an angle bracket.
/// A brace, a comma or a colon does not: `{a,b}.js` is one name, and one ending in an extension ends before them.
fn ends_name(c: char) -> bool {
    c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '<' | '>')
}

/// Whether `integrations/` at byte `at` of `text` starts a name: it starts the text or follows any character but an
/// ASCII letter or digit, so underscore emphasis opens a name and `notintegrations/` is no name.
fn starts_name(text: &str, at: usize) -> bool {
    at.checked_sub(1)
        .and_then(|i| text.as_bytes().get(i))
        .is_none_or(|b| !b.is_ascii_alphanumeric())
}

/// Each script name under `integrations/` (by `is_script`'s extensions) in `text`: from every `integrations/` that
/// starts a name (`starts_name`) to the first character that ends one (`ends_name`), cut to its longest prefix ending
/// in a script extension followed by the end of that part or any character but an ASCII letter or digit — so
/// underscore emphasis closes a name and `.json` is no `.js`. A character outside `integrations/shared/<name>.mjs`'s
/// class stays in the name rather than hiding it; a name holding an `ends_name` character is read only up to it.
fn script_names(text: &str) -> Result<BTreeSet<&str>, String> {
    let script =
        Regex::new(r"\A(.*\.[cm]?[jt]sx?)(?:[^A-Za-z0-9]|\z)").map_err(|e| e.to_string())?;
    Ok(text
        .match_indices("integrations/")
        .filter(|(at, _)| starts_name(text, *at))
        .filter_map(|(at, _)| {
            let name = text.get(at..)?.split(ends_name).next()?;
            script.captures(name)?.get(1).map(|s| s.as_str())
        })
        .collect())
}

/// Whether `name` has the direct `integrations/shared/<name>.mjs` shape `named_by_markdown` reads: when it is
/// refused all the same, the OpenCode package's reader, which reads a name only at a word boundary, found an
/// underscore joined to it.
pub fn direct(name: &str) -> bool {
    name.strip_prefix("integrations/shared/")
        .and_then(|n| n.strip_suffix(".mjs"))
        .is_some_and(|stem| {
            !stem.is_empty()
                && stem
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        })
}

/// Each `(markdown, script)` pair where a tracked Markdown file of a host names a script under `integrations/` that
/// `named_by_markdown` does not read from it as a direct `integrations/shared/<name>.mjs`: the walk would not root
/// it, and the OpenCode package, which roots the same shape from Markdown, would not carry it.
pub fn off_shape<'f>(
    root: &Path,
    files: impl IntoIterator<Item = &'f str>,
) -> Result<Vec<(String, String)>, String> {
    let mut pairs = Vec::new();
    for md in files.into_iter().filter(|f| declares(f)) {
        let md = md.to_owned();
        let named = crate::materialize::scripts_named(root, std::slice::from_ref(&md))?;
        let text = crate::js::read(&root.join(&md)).map_err(|e| format!("{md}: {e}"))?;
        for name in script_names(&text)? {
            if !named.iter().any(|n| n == name) {
                pairs.push((md.clone(), name.to_owned()));
            }
        }
    }
    Ok(pairs)
}
