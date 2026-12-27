//! One file of a skill named in a text: by its path (`rust-review/unsafe.md`), or bare in an agent body beside the
//! skill it names (`` `testing.md` in the `rust-review` skill's directory ``). Each must be there, or a reader is sent
//! to a rubric they cannot open.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::super::SKILLS;
use super::named::named_in_agent;

/// A file of a skill named by its path under `skills/` (`rust-review/unsafe.md`), the directory
/// before it none or `skills/`.
static SKILL_FILE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?:^|skills/|[^A-Za-z0-9_./-])([a-z][a-z0-9-]*)/([A-Za-z0-9_-]+\.md)\b").ok()
});

/// A backticked file name with no directory, in the lower case a skill's own files are named in: `AGENTS.md` is
/// another's.
static BARE_FILE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"`([a-z][a-z0-9-]*\.md)`").ok());

/// Each file of a skill of `skills` that `text` names by its path, as `<skill>/<file>`.
pub fn skill_files(text: &str, skills: &[String]) -> BTreeSet<String> {
    let Some(re) = SKILL_FILE.as_ref() else {
        return BTreeSet::new();
    };
    re.captures_iter(text)
        .filter(|c| skills.iter().any(|s| *s == c[1]))
        .map(|c| format!("{}/{}", &c[1], &c[2]))
        .collect()
}

/// Each of [`skill_files`] that `skills/` under `root` lacks.
pub fn absent_files(text: &str, skills: &[String], root: &Path) -> Vec<String> {
    skill_files(text, skills)
        .into_iter()
        .filter(|f| !root.join(SKILLS).join(f).is_file())
        .map(|f| format!("names the rubric file `{f}`, which {SKILLS}/{f} does not hold"))
        .collect()
}

/// Each bare file name of an agent body that no skill the body names holds.
pub fn absent_bare_files(body: &str, skills: &[String], root: &Path) -> Vec<String> {
    let Some(re) = BARE_FILE.as_ref() else {
        return Vec::new();
    };
    let bare: BTreeSet<&str> = re
        .captures_iter(body)
        .filter_map(|c| c.get(1).map(|m| m.as_str()))
        .collect();
    let named = named_in_agent(body, skills);
    bare.into_iter()
        .filter(|f| {
            !named
                .iter()
                .any(|s| root.join(SKILLS).join(s).join(f).is_file())
        })
        .map(|f| format!("names the file `{f}`, which no skill it names holds under {SKILLS}/"))
        .collect()
}
