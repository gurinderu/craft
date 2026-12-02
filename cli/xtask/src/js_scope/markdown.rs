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

/// Each `(markdown, script)` pair where a tracked Markdown file of a host names a script under `integrations/` (by
/// `is_script`'s extensions) that is not directly `integrations/shared/<name>.mjs`: `named_by_markdown` does not
/// read it, so the walk would not root it, and the OpenCode package, which reads the same shape, would not carry it.
pub fn off_shape<'f>(
    root: &Path,
    files: impl IntoIterator<Item = &'f str>,
) -> Result<Vec<(String, String)>, String> {
    let any = Regex::new(r"(?-u:\b)integrations/[A-Za-z0-9_./-]+\.[cm]?[jt]sx?(?-u:\b)")
        .map_err(|e| e.to_string())?;
    let direct =
        Regex::new(r"\Aintegrations/shared/[A-Za-z0-9_.-]+\.mjs\z").map_err(|e| e.to_string())?;
    let mut pairs = Vec::new();
    for md in files.into_iter().filter(|f| declares(f)) {
        let text = crate::js::read(&root.join(md)).map_err(|e| format!("{md}: {e}"))?;
        let off: BTreeSet<&str> = any
            .find_iter(&text)
            .map(|m| m.as_str())
            .filter(|s| !direct.is_match(s))
            .collect();
        pairs.extend(off.into_iter().map(|s| (md.to_owned(), s.to_owned())));
    }
    Ok(pairs)
}
