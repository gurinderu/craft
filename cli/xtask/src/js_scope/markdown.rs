//! What the Markdown a host hands its model tells it to run: the shared scripts that root `check-js-scope`'s walk,
//! and any other script under `integrations/` it names, which no host may be told to run.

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

/// Each script name under `integrations/` (by `is_script`'s extensions) in `text`: from every `integrations/` at a
/// word boundary to the last script extension before the character that ends the name, so a character outside
/// `integrations/shared/<name>.mjs`'s class stays in the name rather than hiding it.
fn script_names(text: &str) -> Result<BTreeSet<&str>, String> {
    let start = Regex::new(r"(?-u:\b)integrations/").map_err(|e| e.to_string())?;
    let script = Regex::new(r"\A.*\.[cm]?[jt]sx?(?-u:\b)").map_err(|e| e.to_string())?;
    Ok(start
        .find_iter(text)
        .filter_map(|m| {
            let name = text.get(m.start()..)?.split(ends_name).next()?;
            script.find(name).map(|s| s.as_str())
        })
        .collect())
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
