//! One file of a skill named in a text: by its path (`rust-review/unsafe.md`), or, in an agent body, bare
//! (`` `testing.md` ``). Each must be there, or a reader is sent to a rubric they cannot open.
//!
//! A bare name is held to one skill, never to any that holds a file of that name, read in its paragraph (lines up to a
//! blank one):
//! - the skill named for it right after it, `` `testing.md` in the `rust-review` skill's directory ``, other file names
//!   between them (`` beside `SKILL.md` ``) or none;
//! - else the nearest skill named before it, of a list the last one;
//! - with neither, the one skill the whole body names.
//!
//! Where that tells several skills (names with no space between them, `` `a`/`b` ``; a body naming more than one) or
//! none, the path is asked for.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use super::super::SKILLS;
use super::super::args::text::paragraphs;
use super::named::named_in_agent;
use crate::plugins;

/// A file of a skill named by its path under `skills/` (`rust-review/unsafe.md`), the directory
/// before it none or `skills/`.
static SKILL_FILE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(r"(?:^|skills/|[^A-Za-z0-9_./-])([a-z][a-z0-9-]*)/([A-Za-z0-9_-]+\.md)\b").ok()
});

/// A backticked file name with no directory, in the lower case a skill's own files are named in: `AGENTS.md` is
/// another's.
static BARE_FILE: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"`([a-z][a-z0-9-]*\.md)`").ok());

/// The skill named for a bare file by the text right after it: its opening backtick, and its name.
static SKILL_AFTER: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?i)\A(?:[\s,()]|and\b|or\b|beside\b|`[a-z0-9_-]+\.md`)*(?:in|of|from|under)\s+the\s+(`?)(?:(?:{}):)?([a-z][a-z0-9-]*)`?(?:'s)?\s+skill\b",
        plugins::alternatives()
    ))
    .ok()
});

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

/// The skill `after`, the text right after a bare file, names for it: in backticks any name, a wrong one's file being
/// absent; bare, one of `skills` ("the same skill" names none).
fn skill_after(after: &str, skills: &[String]) -> Option<String> {
    let c = SKILL_AFTER.as_ref()?.captures(after)?;
    let name = c[2].to_ascii_lowercase();
    (!c[1].is_empty() || skills.contains(&name)).then_some(name)
}

/// The skills the shortest run of words ending `before` names, by themselves or by the path of a file: one, unless
/// several are read only together, as in `` `a`/`b` ``.
fn nearest(before: &str, skills: &[String]) -> Option<BTreeSet<String>> {
    let mut from = before.len();
    before
        .split_inclusive(char::is_whitespace)
        .rev()
        .find_map(|word| {
            from -= word.len();
            let tail = before.get(from..)?;
            let files = skill_files(tail, skills);
            let by_file = files.iter().filter_map(|f| f.split('/').next());
            let named: BTreeSet<String> = named_in_agent(tail, skills)
                .into_iter()
                .chain(by_file.map(str::to_owned))
                .collect();
            (!named.is_empty()).then_some(named)
        })
}

/// Each bare file name of an agent body that the skill it is held to (the module's doc) lacks, or that no one skill is
/// told for.
pub fn absent_bare_files(body: &str, skills: &[String], root: &Path) -> Vec<String> {
    let Some(re) = BARE_FILE.as_ref() else {
        return Vec::new();
    };
    let mut out = BTreeSet::new();
    for (_, para) in paragraphs(body) {
        for c in re.captures_iter(para) {
            let (Some(whole), file) = (c.get(0), &c[1]) else {
                continue;
            };
            let before = para.get(..whole.start()).unwrap_or_default();
            let after = para.get(whole.end()..).unwrap_or_default();
            let told = skill_after(after, skills).or_else(|| {
                let named = nearest(before, skills)
                    .unwrap_or_else(|| named_in_agent(body, skills).into_iter().collect());
                named.first().filter(|_| named.len() == 1).cloned()
            });
            match told {
                Some(s) if root.join(SKILLS).join(&s).join(file).is_file() => {}
                Some(s) => {
                    out.insert(format!(
                        "names the file `{file}` of the `{s}` skill, which {SKILLS}/{s}/{file} does not hold"
                    ));
                }
                None => {
                    out.insert(format!(
                        "names the file `{file}` and not which skill's it is — name it by its path (`<skill>/{file}`)"
                    ));
                }
            }
        }
    }
    out.into_iter().collect()
}
