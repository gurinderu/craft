//! Where the review delivery loads or links a skill by name: the review's prompts and profiles
//! (`craft_review::prompts::skills::named_skills`, the list the review's prompts resolve against),
//! any prompt template under `content/prompts` (the audit's and the triage's too, which their own
//! crates embed), a skill a string of the binary's non-test code names ([`super::binary`]), a
//! skill a host's shipped script names ([`super::host`]), shipped agent bodies, OpenCode commands,
//! Antigravity CLI delivery files, host wrapper skills, and the review/persistent-`both` skill
//! bodies themselves.

use std::io;
use std::path::Path;
use std::sync::LazyLock;

use craft_review::prompts::skills::{mentioned, named_skills};
use regex::Regex;

use super::super::access;
use super::super::inventory::names;
use super::super::scan::{Scan, md_files};
use super::super::{Report, SKILLS};
use super::{Marks, binary, host};

/// The shipped agents of every host, whose bodies name skills.
const AGENT_DIRS: [&str; 2] = [
    "integrations/claude-code/agents",
    "integrations/opencode/agents",
];
/// OpenCode slash-command templates that route to craft skills.
const OPENCODE_COMMANDS: &str = "integrations/opencode/commands";
/// Non-skill files of the Antigravity CLI delivery.
const AGY_FILES: [&str; 3] = [
    "integrations/agy/launch.md",
    "integrations/agy/package.sh",
    "integrations/agy/run.sh",
];
/// Host-specific wrapper skill directories whose `.md` files route into shared craft skills.
const HOST_SKILL_DIRS: [&str; 3] = [
    "integrations/agy/skills",
    "integrations/opencode/skills",
    "integrations/pi/skills",
];
/// The 9 Rust topic skills currently marked `both` that are excluded from review-link scanning
/// until they split into `rust-review/<topic>.md` and move to `developer` (realm @nick/craft, #977).
const RUST_TOPIC_BOTH_DEFERRED: [&str; 9] = [
    "rust-architecture",
    "rust-concurrency",
    "rust-ecosystem",
    "rust-errors",
    "rust-idioms",
    "rust-performance",
    "rust-testing",
    "rust-traits",
    "rust-unsafe",
];
/// The prompt templates every kind of run renders its tasks from.
const PROMPTS: &str = "content/prompts";
/// Where the review's own list of the skills it loads by name comes from.
const CONTENT: &str =
    "the review's prompts and profiles (craft_review::prompts::skills::named_skills)";
/// Where the binary's non-test strings are taken from.
const BINARY: &str = "the binary's non-test code";
/// Where the hosts' shipped scripts are taken from.
const HOST: &str = "shipped host code";

/// A skill directory a string names: `skills/<name>`, a template (`skills/{name}`) naming none.
static PATH: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"skills/([a-z][a-z0-9-]*)").ok());

/// One place naming one skill.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub place: String,
    pub skill: String,
}

fn at(place: &str, skills: impl IntoIterator<Item = String>) -> impl Iterator<Item = Named> {
    skills.into_iter().map(move |skill| Named {
        place: place.to_owned(),
        skill,
    })
}

/// Every place the review delivery loads or links a skill by name, each source that cannot be read reported.
pub fn all(scan: &Scan<'_>, marks: &Marks, report: &mut Report) -> Vec<Named> {
    let mut out: Vec<Named> = Vec::new();
    match named_skills() {
        Ok(list) => out.extend(at(CONTENT, list)),
        Err(e) => report.fail(CONTENT, [format!("cannot be loaded: {e}")]),
    }
    for f in listed(scan, PROMPTS, md_files, report) {
        let place = format!("{PROMPTS}/{f}");
        if let Some(text) = scan.read(&Path::new(PROMPTS).join(&f), &place, report) {
            let found = joined(mentioned(&text), named_in_string(&text, scan.skills));
            out.extend(at(&place, found));
        }
    }
    match binary::literals(scan.root) {
        Ok(found) => {
            for lit in found {
                let place = format!("{} ({BINARY})", lit.file);
                out.extend(at(&place, named_in_string(&lit.text, scan.skills)));
            }
        }
        Err(e) => report.fail(BINARY, [e]),
    }
    match host::scripts(scan.root) {
        Ok(found) => {
            for script in found {
                let place = format!("{} ({HOST})", script.file);
                out.extend(at(&place, named_in_string(&script.text, scan.skills)));
            }
        }
        Err(e) => report.fail(HOST, [e]),
    }
    for dir in AGENT_DIRS {
        let list = |d: &Path| names(d, ".md", false);
        for f in listed(scan, dir, list, report) {
            let place = format!("{dir}/{f}");
            if let Some(src) = scan.read(&Path::new(dir).join(&f), &place, report) {
                out.extend(at(&place, named_in_agent(&src, scan.skills)));
            }
        }
    }
    scan_host_surfaces(scan, &mut out, report);
    scan_review_skills(scan, marks, &mut out, report);
    out
}

/// Scans OpenCode commands, Antigravity delivery files, and host wrapper skill directories.
fn scan_host_surfaces(scan: &Scan<'_>, out: &mut Vec<Named>, report: &mut Report) {
    let md_top = |d: &Path| names(d, ".md", false);
    for f in listed(scan, OPENCODE_COMMANDS, md_top, report) {
        let place = format!("{OPENCODE_COMMANDS}/{f}");
        if let Some(src) = scan.read(&Path::new(OPENCODE_COMMANDS).join(&f), &place, report) {
            out.extend(at(&place, named_in_string(&src, scan.skills)));
        }
    }
    for file in AGY_FILES {
        if let Some(src) = scan.read(Path::new(file), file, report) {
            out.extend(at(file, named_in_string(&src, scan.skills)));
        }
    }
    for dir in HOST_SKILL_DIRS {
        let wrappers = host_wrappers(&scan.root.join(dir));
        for f in listed(scan, dir, md_files, report) {
            let place = format!("{dir}/{f}");
            if let Some(src) = scan.read(&Path::new(dir).join(&f), &place, report) {
                out.extend(at(
                    &place,
                    named_in_host_skill(&src, scan.skills, &wrappers),
                ));
            }
        }
    }
}

/// Scans Markdown files of every `review`-marked skill and persistent `both` skill.
fn scan_review_skills(scan: &Scan<'_>, marks: &Marks, out: &mut Vec<Named>, report: &mut Report) {
    for skill in scan.skills {
        if !should_scan_skill(skill, marks) {
            continue;
        }
        let dir = format!("{SKILLS}/{skill}");
        for f in listed(scan, &dir, md_files, report) {
            let place = format!("{dir}/{f}");
            if let Some(src) = scan.read(&Path::new(&dir).join(&f), &place, report) {
                out.extend(at(&place, named_in_string(&src, scan.skills)));
            }
        }
    }
}

/// Whether `skill`'s own Markdown files are scanned for links to `developer`-only skills.
pub(super) fn should_scan_skill(name: &str, marks: &Marks) -> bool {
    marks.get(name).is_some_and(|groups| {
        groups.contains(&"review")
            || (groups.contains(&"both") && !RUST_TOPIC_BOTH_DEFERRED.contains(&name))
    })
}

/// Subdirectory names inside a host's `skills/` directory that hold a wrapper `SKILL.md`.
fn host_wrappers(dir: &Path) -> Vec<String> {
    names(dir, "", false)
        .unwrap_or_default()
        .into_iter()
        .filter(|d| dir.join(d).join("SKILL.md").is_file())
        .collect()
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

/// `dir`'s files by `list`; one that cannot be read or holds none is a misconfiguration, not a pass.
fn listed(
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

/// The skills a string of the binary names: each directory by path, and each skill of `skills` its prose names, in
/// any case, as the prompts read one ("the rust-review skill") or as [`access::named_skills`] reads an agent body
/// (`craft:<name>`, a backticked `<name>`, its backticks escaped as a template literal writes them or not); a word
/// naming no skill ("the owning skill") is prose.
pub fn named_in_string(text: &str, skills: &[String]) -> Vec<String> {
    // A JavaScript template literal writes a backtick escaped, which its string holds as a bare one.
    let lower = text.to_ascii_lowercase().replace("\\`", "`");
    let prose = mentioned(text).into_iter().filter(|n| skills.contains(n));
    joined(
        joined(paths_in(text), prose),
        access::named_skills(&lower, skills),
    )
}

/// The skills an agent body names: by a path, or as `access` reads a skill named in its prose.
pub fn named_in_agent(src: &str, skills: &[String]) -> Vec<String> {
    joined(paths_in(src), access::named_skills(src, skills))
}
