//! Where the review delivery loads or links a skill by name: the review's prompts and profiles
//! (`craft_review::prompts::skills::named_skills`, the list the review's prompts resolve against),
//! any prompt template under `content/prompts` (the audit's and the triage's too, which their own
//! crates embed), a skill a string of the binary's non-test code names ([`super::binary`]), a
//! skill a host's shipped script names ([`super::host`]), shipped agent bodies, OpenCode commands,
//! Antigravity CLI delivery files, host wrapper skills, and the bodies of the `review` and `both`
//! skills themselves. A name may be one rubric file of a skill (`rust-review/unsafe.md`): it is held
//! to its skill's mark, and where a scanned text names one the file must be there ([`super::files`]). The references
//! of the same texts under craft's prefixes are resolved here too ([`Scan::refer`]), with those of the docs [`HOST_DOCS`]
//! lists, but for the profiles', which `super::super::docs` reads, and the skills', the Claude Code agents' and the
//! engines', which the scan reads itself.

use std::collections::BTreeSet;
use std::io;
use std::path::{Component, Path};
use std::sync::LazyLock;

use craft_review::prompts::skills::{mentioned, named_skills};
use regex::Regex;

use super::super::access;
use super::super::inventory::names;
use super::super::refs::Refs;
use super::super::scan::{ENGINES, Scan, md_files};
use super::super::{AGENTS, Report, SKILLS};
use super::files::{absent_bare_files, absent_files, skill_files};
use super::{Marks, binary, host};
use crate::js;
use crate::plugins;

/// The shipped agents of every host, whose bodies name skills.
const AGENT_DIRS: [&str; 2] = [AGENTS, "integrations/opencode/agents"];
/// OpenCode slash-command templates that route to craft skills.
const OPENCODE_COMMANDS: &str = "integrations/opencode/commands";
/// Non-skill files of the Antigravity CLI delivery.
const AGY_FILES: [&str; 3] = [
    "integrations/agy/launch.md",
    "integrations/agy/package.sh",
    "integrations/agy/run.sh",
];
/// Texts a host's user reads, for their references alone: Antigravity's and pi's READMEs and OpenCode's installer. The
/// OpenCode and Codex READMEs are read in `super::super::docs`.
const HOST_DOCS: [&str; 3] = [
    "integrations/agy/README.md",
    "integrations/opencode/install.sh",
    "integrations/pi/README.md",
];
/// Host-specific wrapper skill directories whose `.md` files route into shared craft skills.
const HOST_SKILL_DIRS: [&str; 3] = [
    "integrations/agy/skills",
    "integrations/opencode/skills",
    "integrations/pi/skills",
];
/// The prompt templates every kind of run renders its tasks from.
pub const PROMPTS: &str = "content/prompts";
/// Where the review's own list of the skills it loads by name comes from.
const CONTENT: &str =
    "the review's prompts and profiles (craft_review::prompts::skills::named_skills)";
/// Where the binary's non-test strings are taken from.
pub const BINARY: &str = "the binary's non-test code";
/// Where the hosts' shipped scripts are taken from.
pub const HOST: &str = "shipped host code";
/// The other hosts' delivery texts, as the scan counts the references it read in them.
const HOST_TEXTS: &str = "host texts";

/// A skill directory a string names: `skills/<name>`, a template (`skills/{name}`) naming none.
static PATH: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"skills/([a-z][a-z0-9-]*)").ok());

/// A relative `<skill>/SKILL.md` path (such as `skill_file!("nixos/SKILL.md")`).
static SKILL_MD_PATH: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?:^|[^A-Za-z0-9_.-])([a-z][a-z0-9-]*)/SKILL\.md\b").ok());

/// One token in a skill list: optionally wrapped in a matching pair of backticks, single quotes,
/// or double quotes so separate quoted/backticked spans cannot bridge across a comma.
static LIST_TOKEN: LazyLock<String> = LazyLock::new(|| {
    let name = format!("(?:(?:{}):)?[A-Za-z0-9_.-]+", plugins::alternatives());
    format!("(?:`{name}`|'{name}'|\"{name}\"|{name})")
});

/// Separator between tokens in a skill list: `/`, `|`, `+`, `,`, `, and/or`/`and`/`or`, or bare
/// `and/or`/`and`/`or` (case-insensitive, with optional horizontal spaces and line wraps).
const LIST_SEP: &str = r"(?:[ \t]*[/|+][ \t\r\n]*|[ \t]*,[ \t\r\n]*(?:(?i:and/or|and|or)[ \t\r\n]+)?|[ \t\r\n]+(?i:and/or|and|or)[ \t\r\n]+)";

/// A `/`, `|`, `+`, `,`, or `and`/`or`-separated skill list of two or more tokens.
static SKILL_LIST: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let token = LIST_TOKEN.as_str();
    Regex::new(&format!("{token}(?:{LIST_SEP}{token})+")).ok()
});

/// Splits a [`SKILL_LIST`] match back into its individual tokens.
static SKILL_LIST_SEP: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(LIST_SEP).ok());

/// One place naming one skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub place: String,
    pub skill: String,
}

/// Each of `names` at `place`, a rubric file of a skill (`rust-review/unsafe.md`) as its skill.
fn at(place: &str, names: impl IntoIterator<Item = String>) -> impl Iterator<Item = Named> {
    names.into_iter().map(move |name| Named {
        place: place.to_owned(),
        skill: name.split('/').next().unwrap_or_default().to_owned(),
    })
}

/// Every place the review delivery loads or links a skill by name, each source that cannot be read reported.
pub fn all(scan: &Scan<'_>, marks: &Marks, report: &mut Report) -> Vec<Named> {
    let mut out: Vec<Named> = Vec::new();
    match named_skills() {
        Ok(list) => out.extend(at(CONTENT, list)),
        Err(e) => report.fail(CONTENT, [format!("cannot be loaded: {e}")]),
    }
    scan_dir(scan, PROMPTS, md_files, &mut out, report, |text| {
        joined(mentioned(text), named_in_string(text, scan.skills))
    });
    match binary::literals(scan.root, scan.skills) {
        Ok(found) => {
            for lit in found {
                let place = format!("{} ({BINARY})", lit.file);
                report.fail(&place, absent_files(&lit.text, scan.skills, scan.root));
                scan.refer(BINARY, &lit.file, &place, &lit.text, report);
                out.extend(at(&place, named_in_string(&lit.text, scan.skills)));
            }
        }
        Err(e) => report.fail(BINARY, [e]),
    }
    match host::scripts(scan.root, scan.skills) {
        Ok(found) => {
            for script in found {
                let place = format!("{} ({HOST})", script.file);
                let text = unescape_js_delims(&script.text);
                report.fail(&place, absent_files(&text, scan.skills, scan.root));
                if !is_engine(&script.file) {
                    scan.refer(HOST, &script.file, &place, &text, report);
                }
                out.extend(at(&place, named_in_js(&script.text, scan.skills)));
            }
        }
        Err(e) => report.fail(HOST, [e]),
    }
    for dir in AGENT_DIRS {
        scan_dir(
            scan,
            dir,
            |d| names(d, ".md", false),
            &mut out,
            report,
            |src| named_in_agent(src, scan.skills),
        );
    }
    scan_host_surfaces(scan, &mut out, report);
    scan_review_skills(scan, marks, &mut out, report);
    let mut seen = BTreeSet::new();
    out.retain(|n| seen.insert((n.place.clone(), n.skill.clone())));
    out
}

/// Whether `file` is an authored engine, whose references the scan reads itself.
fn is_engine(file: &str) -> bool {
    Path::new(file).parent() == Some(Path::new(ENGINES)) && file.ends_with(".js")
}

/// Reads `rel` (reported at `place`), resolves its references and emits every skill `extract` or a relative Markdown
/// link finds in it.
fn scan_file(
    scan: &Scan<'_>,
    rel: &Path,
    place: &str,
    out: &mut Vec<Named>,
    report: &mut Report,
    extract: impl FnOnce(&str) -> Vec<String>,
) {
    if let Some(src) = scan.read(rel, place, report) {
        report.fail(place, absent_files(&src, scan.skills, scan.root));
        if !rel.starts_with(SKILLS) && !rel.starts_with(AGENTS) {
            let prompt = rel.starts_with(PROMPTS);
            let source = if prompt { PROMPTS } else { HOST_TEXTS };
            scan.refer(source, place, place, &src, report);
        }
        if AGENT_DIRS.iter().any(|d| rel.starts_with(d)) {
            report.fail(place, absent_bare_files(&src, scan.skills, scan.root));
        }
        let found = joined(
            extract(&src),
            linked_skills(&scan.patterns.refs, rel, &src, scan.skills),
        );
        out.extend(at(place, found));
    }
}

/// Walks `dir` by `list`, reads each file and emits every skill `extract` or a relative link finds.
fn scan_dir(
    scan: &Scan<'_>,
    dir: &str,
    list: impl Fn(&Path) -> io::Result<Vec<String>>,
    out: &mut Vec<Named>,
    report: &mut Report,
    extract: impl Fn(&str) -> Vec<String>,
) {
    for f in listed(scan, dir, list, report) {
        let rel = Path::new(dir).join(&f);
        let place = format!("{dir}/{f}");
        scan_file(scan, &rel, &place, out, report, &extract);
    }
}

/// Scans OpenCode commands, Antigravity delivery files, host docs, and host wrapper skill directories.
fn scan_host_surfaces(scan: &Scan<'_>, out: &mut Vec<Named>, report: &mut Report) {
    scan_dir(scan, OPENCODE_COMMANDS, md_files, out, report, |src| {
        named_in_string(src, scan.skills)
    });
    for file in AGY_FILES {
        scan_file(scan, Path::new(file), file, out, report, |src| {
            named_in_string(src, scan.skills)
        });
    }
    for doc in HOST_DOCS {
        if let Some(src) = scan.read(Path::new(doc), doc, report) {
            scan.refer(HOST_TEXTS, doc, doc, &src, report);
        }
    }
    for dir in HOST_SKILL_DIRS {
        let files = listed(scan, dir, md_files, report);
        let wrappers = host_wrappers(&files);
        for f in files {
            let rel = Path::new(dir).join(&f);
            let place = format!("{dir}/{f}");
            scan_file(scan, &rel, &place, out, report, |src| {
                named_in_host_skill(src, scan.skills, &wrappers)
            });
        }
    }
}

/// Scans Markdown files of every `review` and `both` skill.
fn scan_review_skills(scan: &Scan<'_>, marks: &Marks, out: &mut Vec<Named>, report: &mut Report) {
    for skill in scan.skills {
        if !should_scan_skill(skill, marks) {
            continue;
        }
        let dir = format!("{SKILLS}/{skill}");
        scan_dir(scan, &dir, md_files, out, report, |src| {
            named_in_string(src, scan.skills)
        });
    }
}

/// Whether `skill`'s own Markdown files are scanned for links to `developer`-only skills.
pub(super) fn should_scan_skill(name: &str, marks: &Marks) -> bool {
    marks
        .get(name)
        .is_some_and(|groups| groups.contains(&"review") || groups.contains(&"both"))
}

/// Direct subdirectory names under a host's `skills/` directory whose `md_files` listing holds a
/// wrapper `<dir>/SKILL.md`.
pub(super) fn host_wrappers(files: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for f in files {
        let mut comps = Path::new(f).components();
        if let (Some(Component::Normal(dir)), Some(Component::Normal(file)), None) =
            (comps.next(), comps.next(), comps.next())
            && file == "SKILL.md"
            && let Some(name) = dir.to_str()
        {
            out.push(name.to_owned());
        }
    }
    out
}

/// Skills named in a host wrapper skill file: like [`named_in_string`], except a path pointing to
/// one of that host's own wrapper directories (not a shared `skills/<name>`) is ignored.
pub(super) fn named_in_host_skill(
    src: &str,
    skills: &[String],
    wrappers: &[String],
) -> Vec<String> {
    named_in_string(src, skills)
        .into_iter()
        .filter(|n| skills.contains(n) || !wrappers.contains(n))
        .collect()
}

/// Skills reached by relative Markdown links from `file_rel` (such as `[guide](../rust-web/SKILL.md)`
/// or `../../rust-web/SKILL.md`) that normalize into `skills/<other>/...` for a known `<other>`.
pub(super) fn linked_skills(
    refs: &Refs,
    file_rel: &Path,
    src: &str,
    skills: &[String],
) -> Vec<String> {
    let parent = file_rel.parent().unwrap_or_else(|| Path::new(""));
    let mut out = Vec::new();
    for link in refs.md_links(src) {
        let resolved = js::join(parent, &link);
        let mut comps = resolved.components();
        if let (
            Some(Component::Normal(first)),
            Some(Component::Normal(second)),
            Some(Component::Normal(_)),
        ) = (comps.next(), comps.next(), comps.next())
            && first == SKILLS
            && let Some(name) = second.to_str()
            && skills.iter().any(|s| s == name)
            && !out.iter().any(|n| n == name)
        {
            out.push(name.to_owned());
        }
    }
    out
}

/// `dir`'s files by `list`; one that cannot be read or holds none is a misconfiguration, not a pass.
pub fn listed(
    scan: &Scan<'_>,
    dir: &str,
    list: impl Fn(&Path) -> io::Result<Vec<String>>,
    report: &mut Report,
) -> Vec<String> {
    let place = format!("{dir}/");
    match list(&scan.root.join(dir)) {
        Ok(found) if found.is_empty() => {
            report.fail(
                &place,
                [
                    "no files found — nothing was checked (this is a misconfiguration, not a pass)"
                        .to_owned(),
                ],
            );
            found
        }
        Ok(found) => found,
        Err(e) => {
            report.fail(&place, [format!("cannot be read: {e}")]);
            Vec::new()
        }
    }
}

/// The skill directories `text` names by path, each once, in order.
pub fn paths_in(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let Some(re) = PATH.as_ref() else {
        return out;
    };
    for c in re.captures_iter(text) {
        if !out.iter().any(|n| *n == c[1]) {
            out.push(c[1].to_owned());
        }
    }
    out
}

/// `first`, then each of `more` it lacks.
fn joined(mut first: Vec<String>, more: impl IntoIterator<Item = String>) -> Vec<String> {
    for name in more {
        if !first.contains(&name) {
            first.push(name);
        }
    }
    first
}

fn is_word_byte(b: Option<&u8>) -> bool {
    b.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_')
}

/// Whether `bytes[i..i + len]` stands on word boundaries and is not immediately followed by a file
/// extension (`.md`, `.rs`, ...), so `prompts/lens-briefs/nix-packaging.md` is not mistaken for a
/// bare skill name while sentence-ending `rust-ownership.` still matches.
fn is_bare_token(bytes: &[u8], i: usize, len: usize) -> bool {
    let end = i + len;
    if i > 0 && is_word_byte(bytes.get(i - 1)) {
        return false;
    }
    if is_word_byte(bytes.get(end)) {
        return false;
    }
    !(bytes.get(end) == Some(&b'.') && bytes.get(end + 1).is_some_and(u8::is_ascii_alphanumeric))
}

fn skip_hws_left(bytes: &[u8], pos: usize) -> usize {
    bytes
        .get(..pos)
        .and_then(|s| s.iter().rposition(|b| !matches!(*b, b' ' | b'\t')))
        .map_or(0, |idx| idx + 1)
}

fn skip_hws_right(bytes: &[u8], pos: usize) -> usize {
    bytes
        .get(pos..)
        .and_then(|s| s.iter().position(|b| !matches!(*b, b' ' | b'\t')))
        .map_or(bytes.len(), |off| pos + off)
}

/// Decodes common JS/TS string and template-literal delimiter escapes (`\n`, `\r`, `\t`, `\"`,
/// `\'`, `` \` ``) so raw JS/TS host scripts are scanned symmetrically with decoded Rust strings.
pub fn unescape_js_delims(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('`') => out.push('`'),
            Some('\\') | None => out.push('\\'),
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
        }
    }
    out
}

/// Whether `bytes[i..i + len]` sits as a single-slug entry in a labeled list (`Nix: nixos;`,
/// `Nix: nixos.`, `Nix: 'nixos'`, `fix_pointer = "specs"`, `'Nix: nixos'`, `(Nix: nixos)`):
/// preceded by `:` or `=` plus optional horizontal spaces and an optional opening quote. When an
/// opening quote sits between `:`/`=` and the slug, the matching closing quote must immediately
/// follow the slug (ignoring horizontal spaces) so quoted prose strings like `"debugging, step"`
/// are not falsely matched.
fn is_labeled_entry(bytes: &[u8], i: usize, len: usize) -> bool {
    let mut j = skip_hws_left(bytes, i);
    let open_quote = (j > 0)
        .then(|| bytes.get(j - 1).copied())
        .flatten()
        .filter(|b| matches!(b, b'\'' | b'"' | b'`'));
    if open_quote.is_some() {
        j = skip_hws_left(bytes, j - 1);
    }
    let labeled = j > 0 && matches!(bytes.get(j - 1), Some(b':' | b'='));
    let k = skip_hws_right(bytes, i + len);
    let end_delim = open_quote.map_or_else(
        || {
            matches!(
                bytes.get(k),
                None | Some(
                    b';' | b')'
                        | b','
                        | b'.'
                        | b'+'
                        | b'|'
                        | b'\''
                        | b'"'
                        | b'`'
                        | b']'
                        | b'}'
                        | b'\n'
                        | b'\r'
                )
            )
        },
        |q| bytes.get(k) == Some(&q),
    );
    labeled && end_delim
}

/// Extracts maximal chains of tokens separated by `/`, `|`, `+`, `,`, or `and`/`or`/`and/or`
/// (with optional whitespace/line-wraps, optional plugin prefixes, and paired quotes/backticks),
/// trimming sentence-ending `.` from each token while keeping file extensions like `.md` intact,
/// and emits every known skill from any chain holding at least two distinct skills.
fn bare_skill_lists(text: &str, skills: &[String], out: &mut Vec<String>) {
    let (Some(list_re), Some(sep_re)) = (SKILL_LIST.as_ref(), SKILL_LIST_SEP.as_ref()) else {
        return;
    };
    for m in list_re.find_iter(text) {
        let mut hits: Vec<&str> = Vec::new();
        for part in sep_re.split(m.as_str()) {
            let tok = part
                .trim_matches(|c| matches!(c, '`' | '\'' | '"'))
                .trim_end_matches('.');
            let tok = plugins::unprefixed(tok);
            if skills.iter().any(|s| s == tok) && !hits.contains(&tok) {
                hits.push(tok);
            }
        }
        if hits.len() >= 2 {
            for h in hits {
                if !out.iter().any(|n| n == h) {
                    out.push(h.to_owned());
                }
            }
        }
    }
}

/// Bare lowercase skill slugs named outside paths/backticks/prefixes:
/// - any hyphenated skill slug (`s.contains('-')`) on word boundaries (not followed by `.<alnum>`),
/// - any skill slug in a `/`, `|`, `+`, `,`, or `and`/`or`-separated skill list with at least two
///   distinct known skills,
/// - any single-word skill slug as a labeled list entry (`Nix: nixos;`, `Nix: 'nixos'`,
///   `fix_pointer = "specs"`).
pub(super) fn bare_slugs(text: &str, skills: &[String]) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    for s in skills {
        if s.contains('-') {
            if text
                .match_indices(s.as_str())
                .any(|(i, _)| is_bare_token(bytes, i, s.len()))
            {
                out.push(s.clone());
            }
        } else if text
            .match_indices(s.as_str())
            .any(|(i, _)| is_bare_token(bytes, i, s.len()) && is_labeled_entry(bytes, i, s.len()))
        {
            out.push(s.clone());
        }
    }
    bare_skill_lists(text, skills, &mut out);
    out
}

/// Relative `<skill>/SKILL.md` paths whose `<skill>` is in `skills` (such as
/// `skill_file!("nixos/SKILL.md")`).
fn skill_md_paths(text: &str, skills: &[String]) -> Vec<String> {
    let Some(re) = SKILL_MD_PATH.as_ref() else {
        return Vec::new();
    };
    re.captures_iter(text)
        .filter_map(|c| {
            let name = &c[1];
            skills.iter().any(|s| s == name).then(|| name.to_owned())
        })
        .collect()
}

/// Whether `text` may name a skill in any form [`named_in_string`] reads: a path/backtick/prefix
/// or "skill" ([`access::may_name`]), a bare skill slug ([`bare_slugs`]), or a file of a skill
/// ([`skill_files`]).
pub(super) fn may_reference(text: &str, skills: &[String]) -> bool {
    access::may_name(text)
        || !bare_slugs(text, skills).is_empty()
        || !skill_files(text, skills).is_empty()
}

/// [`may_reference`] for raw JS/TS source text whose string delimiter escapes have not been decoded.
pub(super) fn may_reference_js(text: &str, skills: &[String]) -> bool {
    let decoded = unescape_js_delims(text);
    may_reference(&decoded, skills)
}

/// The skills a string names: each directory by path, each skill of `skills` its prose names in
/// any case as the prompts read one ("the rust-review skill") or as [`access::named_skills`] reads
/// an agent body (`craft:<name>`, a backticked `<name>`), relative `<skill>/SKILL.md` paths, and
/// bare word-bounded skill slugs ([`bare_slugs`]); a word naming no skill ("the owning skill") is
/// prose. Does not decode JS string escapes — raw JS/TS source uses [`named_in_js`].
pub fn named_in_string(text: &str, skills: &[String]) -> Vec<String> {
    let lower = text.to_ascii_lowercase();
    let prose = mentioned(text).into_iter().filter(|n| skills.contains(n));
    joined(
        joined(
            joined(joined(paths_in(text), skill_md_paths(text, skills)), prose),
            access::named_skills(&lower, skills),
        ),
        bare_slugs(text, skills),
    )
}

/// [`named_in_string`] for raw JS/TS host script text whose string delimiter escapes are decoded
/// once before scanning, matching the decoded Rust literals from [`binary::literals`].
pub(super) fn named_in_js(text: &str, skills: &[String]) -> Vec<String> {
    let decoded = unescape_js_delims(text);
    named_in_string(&decoded, skills)
}

/// The skills an agent body names: by path, case-insensitive prose/prefix/backtick reference,
/// relative `<skill>/SKILL.md` path, or bare skill slug.
pub fn named_in_agent(src: &str, skills: &[String]) -> Vec<String> {
    named_in_string(src, skills)
}
