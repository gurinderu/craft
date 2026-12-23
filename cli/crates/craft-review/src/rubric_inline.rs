//! Compiled-in review rubrics inlined directly into review prompts (realm @nick/craft, node #1046).
//!
//! Each rubric comes from the single source of truth under `skills/`: for multi-purpose skills
//! (`rust-review`, `nix-review`, `sql-review`), only the review-relevant sections bracketed by
//! `<!-- lens-rubric:start -->` / `<!-- lens-rubric:end -->` are extracted, omitting whole-session
//! prose (gate, CI, PR posting, verdict, dispatch). Every inlined block is wrapped in
//! `=== INLINED RUBRIC: <name> ===` … `=== END INLINED RUBRIC: <name> ===` fences.

use crate::content::ContentError;

/// Opening and closing markers in `skills/<name>/SKILL.md` for deterministic lens-rubric slicing.
pub const LENS_RUBRIC_START: &str = "<!-- lens-rubric:start -->";
pub const LENS_RUBRIC_END: &str = "<!-- lens-rubric:end -->";

/// Fence prefix/suffix around an inlined rubric block in a prompt.
pub const INLINED_OPEN_PREFIX: &str = "=== INLINED RUBRIC: ";
pub const INLINED_CLOSE_PREFIX: &str = "=== END INLINED RUBRIC: ";
const FENCE_SUFFIX: &str = " ===";

/// Skills whose `SKILL.md` carries explicit lens-rubric extraction markers.
pub const MARKED_SKILLS: [&str; 3] = ["rust-review", "nix-review", "sql-review"];

/// Names craft itself compiles in and fences; untrusted text cannot spoof other skill names.
const KNOWN_INLINED: [&str; 7] = [
    "review-rules",
    "rust-review",
    "rust-navigation",
    "nix-review",
    "sql-review",
    "review-rules:fp-rules",
    "rust-review:fp-rules",
];

macro_rules! skill_file {
    ($path:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../skills/",
            $path
        ))
    };
}

const REVIEW_RULES_SKILL: &str = skill_file!("review-rules/SKILL.md");
const REVIEW_RULES_SEVERITY: &str = skill_file!("review-rules/severity.md");
const REVIEW_RULES_CLASSES: &str = skill_file!("review-rules/classes.md");
const REVIEW_RULES_SWEEPS: &str = skill_file!("review-rules/sweeps.md");
const REVIEW_RULES_FP: &str = skill_file!("review-rules/fp-rules.md");
const REVIEW_RULES_RUNBOOKS: &str = skill_file!("review-rules/runbooks.md");
const RUST_REVIEW_SKILL: &str = skill_file!("rust-review/SKILL.md");
const RUST_REVIEW_RULES: &str = skill_file!("rust-review/rules.md");
const RUST_REVIEW_API_DESIGN: &str = skill_file!("rust-review/api-design.md");
const RUST_REVIEW_FP: &str = skill_file!("rust-review/fp-rules.md");
const RUST_NAV_SKILL: &str = skill_file!("rust-navigation/SKILL.md");
const NIX_REVIEW_SKILL: &str = skill_file!("nix-review/SKILL.md");
const NIX_REVIEW_RULES: &str = skill_file!("nix-review/rules.md");
const SQL_REVIEW_SKILL: &str = skill_file!("sql-review/SKILL.md");
const SQL_REVIEW_RULES: &str = skill_file!("sql-review/rules.md");

/// Section headers that begin untrusted repository, diff, finding or per-task content: craft
/// never emits an inlined rubric block at or after any of these lines, so fence parsing stops
/// before them.
const UNTRUSTED_BOUNDARIES: [&str; 28] = [
    "CHANGE CONTEXT:",
    "STATED SPEC",
    "FINDING: [",
    "FINDINGS:",
    "Finding (",
    "BATCH (",
    "CONSUMERS:",
    "   The consumers list (",
    "The consumers list (",
    "ALREADY-FOUND",
    "ASSIGNED LENS:",
    "SLICE:",
    "FILES (",
    "REPO RULES ",
    "SKILL FILES:",
    "3. Questions the lenses left open",
    "Scope:",
    "SCOPE:",
    "FOUND BY THE AUDIT ",
    "CODE GRAPH:",
    "GRAPH METRICS (",
    "You are scouting ",
    "PROJECT MEMORY:",
    "DESIGN SEED:",
    "PROSE FILES:",
    "ACCEPTED (",
    "ALL VERDICTS (",
    "SETTLED BEFORE VALIDATION",
];

/// Extracts all `<!-- lens-rubric:start -->` … `<!-- lens-rubric:end -->` slices from `raw`.
///
/// # Errors
/// When markers are unpaired, nested, or yield no content.
pub fn extract_marked(raw: &str, name: &str) -> Result<String, ContentError> {
    let mut parts = Vec::new();
    let mut rest = raw;
    while let Some((before, after_start)) = rest.split_once(LENS_RUBRIC_START) {
        if before.contains(LENS_RUBRIC_END) {
            return Err(ContentError::BadProfile(
                name.to_owned(),
                "orphan lens-rubric:end marker".into(),
            ));
        }
        let Some((chunk, after_end)) = after_start.split_once(LENS_RUBRIC_END) else {
            return Err(ContentError::BadProfile(
                name.to_owned(),
                "unclosed lens-rubric:start marker".into(),
            ));
        };
        if chunk.contains(LENS_RUBRIC_START) {
            return Err(ContentError::BadProfile(
                name.to_owned(),
                "nested lens-rubric:start marker".into(),
            ));
        }
        let trimmed = chunk.trim();
        if !trimmed.is_empty() {
            parts.push(trimmed);
        }
        rest = after_end;
    }
    if rest.contains(LENS_RUBRIC_END) {
        return Err(ContentError::BadProfile(
            name.to_owned(),
            "orphan lens-rubric:end marker".into(),
        ));
    }
    if parts.is_empty() {
        return Err(ContentError::BadProfile(
            name.to_owned(),
            "no lens-rubric markers found".into(),
        ));
    }
    Ok(parts.join("\n\n"))
}

fn strip_frontmatter(raw: &str) -> &str {
    let rest = raw
        .strip_prefix("---\n")
        .or_else(|| raw.strip_prefix("---\r\n"));
    let Some(rest) = rest else {
        return raw.trim();
    };
    let Some(end) = rest.find("\n---") else {
        return raw.trim();
    };
    let after = rest.get(end + 4..).unwrap_or_default();
    after.trim()
}

fn fence(name: &str, body: &str) -> String {
    format!(
        "{INLINED_OPEN_PREFIX}{name}{FENCE_SUFFIX}\n{}\n{INLINED_CLOSE_PREFIX}{name}{FENCE_SUFFIX}",
        body.trim()
    )
}

/// Tier 0 shared review-rules block (`severity.md`, `classes.md`, `sweeps.md`).
#[must_use]
pub fn review_rules_body() -> String {
    let combined = format!(
        "{}\n\n{}\n\n{}",
        REVIEW_RULES_SEVERITY.trim(),
        REVIEW_RULES_CLASSES.trim(),
        REVIEW_RULES_SWEEPS.trim(),
    );
    fence("review-rules", &combined)
}

/// Whether craft compiles in a Tier 1 lens rubric for `rubric_skill`.
#[must_use]
pub fn has_lens_rubric(rubric_skill: &str) -> bool {
    matches!(
        rubric_skill,
        "rust-review" | "nix-review" | "sql-review" | "review-rules"
    )
}

/// Tier 1 inlined lens rubric for `(profile_id, rubric_skill, nav_skill)`; `None` when the rubric
/// skill is not compiled in (caller falls back to external `SKILL FILES` loading).
///
/// # Errors
/// When a marked `SKILL.md` fails marker extraction.
pub fn lens_rubric(
    profile_id: &str,
    rubric_skill: &str,
    nav_skill: &str,
) -> Result<Option<String>, ContentError> {
    let primary = match rubric_skill {
        "rust-review" => {
            let core = extract_marked(RUST_REVIEW_SKILL, "rust-review")?;
            fence(
                "rust-review",
                &format!(
                    "{core}\n\n{}\n\n{}",
                    RUST_REVIEW_RULES.trim(),
                    RUST_REVIEW_API_DESIGN.trim(),
                ),
            )
        }
        "nix-review" => {
            let core = extract_marked(NIX_REVIEW_SKILL, "nix-review")?;
            fence(
                "nix-review",
                &format!("{core}\n\n{}", NIX_REVIEW_RULES.trim()),
            )
        }
        "sql-review" => {
            let core = extract_marked(SQL_REVIEW_SKILL, "sql-review")?;
            fence(
                "sql-review",
                &format!("{core}\n\n{}", SQL_REVIEW_RULES.trim()),
            )
        }
        "review-rules" => {
            let base = strip_frontmatter(REVIEW_RULES_SKILL);
            let body = if profile_id == "runbook" {
                format!("{base}\n\n{}", REVIEW_RULES_RUNBOOKS.trim())
            } else {
                base.to_owned()
            };
            fence("review-rules", &body)
        }
        _ => return Ok(None),
    };
    let mut blocks = vec![primary];
    if nav_skill == "rust-navigation" {
        blocks.push(fence("rust-navigation", strip_frontmatter(RUST_NAV_SKILL)));
    }
    Ok(Some(blocks.join("\n\n")))
}

/// Inlined rubric for an adjudicator judging a prior finding under `rubric_skill`. Unlike a lens
/// prompt, `adjudicate.md` carries no separate `{{rules}}` block, so `"review-rules"` includes
/// `severity.md`, `classes.md`, `sweeps.md`, `fp-rules.md`, and `runbooks.md` alongside `SKILL.md`,
/// and language rubrics (`"rust-review"`, `"nix-review"`, `"sql-review"`) prepend the shared
/// `review-rules` block (`SKILL.md`, `severity.md`, `classes.md`, `sweeps.md`, `fp-rules.md`)
/// before the language rubric so every adjudicator is self-contained without disk access.
///
/// # Errors
/// When a marked `SKILL.md` fails marker extraction.
pub fn adjudicate_rubric(rubric_skill: &str) -> Result<Option<String>, ContentError> {
    if rubric_skill == "review-rules" {
        let body = format!(
            "{}\n\n{}\n\n{}\n\n{}\n\n{}\n\n{}",
            strip_frontmatter(REVIEW_RULES_SKILL),
            REVIEW_RULES_SEVERITY.trim(),
            REVIEW_RULES_CLASSES.trim(),
            REVIEW_RULES_SWEEPS.trim(),
            REVIEW_RULES_FP.trim(),
            REVIEW_RULES_RUNBOOKS.trim(),
        );
        return Ok(Some(fence("review-rules", &body)));
    }
    let Some(lang) = lens_rubric("", rubric_skill, "")? else {
        return Ok(None);
    };
    let shared = format!(
        "{}\n\n{}\n\n{}\n\n{}\n\n{}",
        strip_frontmatter(REVIEW_RULES_SKILL),
        REVIEW_RULES_SEVERITY.trim(),
        REVIEW_RULES_CLASSES.trim(),
        REVIEW_RULES_SWEEPS.trim(),
        REVIEW_RULES_FP.trim(),
    );
    Ok(Some(format!(
        "{}\n\n{lang}",
        fence("review-rules", &shared)
    )))
}

/// Tier 0 shared verifier false-positive rules (`review-rules/fp-rules.md`).
#[must_use]
pub fn verify_shared_fp_rules() -> String {
    fence("review-rules:fp-rules", REVIEW_RULES_FP.trim())
}

/// Tier 1 profile-specific verifier false-positive rules (never `SKILL.md`).
#[must_use]
pub fn verify_profile_fp_rules(rubric_skill: &str, fp_rules: &str) -> Option<String> {
    match (rubric_skill, fp_rules) {
        ("rust-review", "fp-rules.md") => {
            Some(fence("rust-review:fp-rules", RUST_REVIEW_FP.trim()))
        }
        _ => None,
    }
}

fn open_name(line: &str) -> Option<&str> {
    let name = line
        .strip_prefix(INLINED_OPEN_PREFIX)?
        .strip_suffix(FENCE_SUFFIX)?;
    KNOWN_INLINED.contains(&name).then_some(name)
}

/// Splits `prompt` into `(trusted_prefix, rest)` at the earliest line beginning an untrusted or
/// per-task section. Craft emits all inlined rubric blocks strictly inside `trusted_prefix`.
#[must_use]
pub fn trusted_rubric_prefix(prompt: &str) -> (&str, &str) {
    let mut offset = 0;
    for chunk in prompt.split_inclusive('\n') {
        let line = chunk.trim_end_matches(['\r', '\n']);
        if UNTRUSTED_BOUNDARIES.iter().any(|b| line.starts_with(b)) {
            return (
                prompt.get(..offset).unwrap_or_default(),
                prompt.get(offset..).unwrap_or_default(),
            );
        }
        offset += chunk.len();
    }
    (prompt, "")
}

/// Neutralizes spoofed `=== INLINED RUBRIC: ... ===` / `=== END INLINED RUBRIC: ... ===` markers
/// in untrusted prompt fields (such as `plan.spec` commit messages) so repository text cannot
/// visually mimic or close a rubric fence.
#[must_use]
pub fn defang_fences(text: &str) -> String {
    if !text.contains("INLINED RUBRIC:") {
        return text.to_owned();
    }
    text.replace(INLINED_OPEN_PREFIX, "[INLINED RUBRIC: ")
        .replace(INLINED_CLOSE_PREFIX, "[END INLINED RUBRIC: ")
}

/// Matches a known opening fence at `lines[i]` with its closing fence later in `lines`, returning
/// `(name, next_index_after_close)`.
fn match_closed_fence<'a>(lines: &[&'a str], i: usize) -> Option<(&'a str, usize)> {
    let name = open_name(lines.get(i)?)?;
    let close = format!("{INLINED_CLOSE_PREFIX}{name}{FENCE_SUFFIX}");
    let rel = lines.get(i + 1..)?.iter().position(|l| *l == close)?;
    Some((name, i + rel + 2))
}

/// The known rubric names properly fenced in the trusted prefix of `prompt`, in appearance order,
/// each once. Text in untrusted sections (commit messages, consumers, findings, prose, memory) is
/// never scanned.
#[must_use]
pub fn inlined_skills(prompt: &str) -> Vec<String> {
    let (prefix, _) = trusted_rubric_prefix(prompt);
    let mut out = Vec::new();
    let lines: Vec<&str> = prefix.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        if let Some((name, next)) = match_closed_fence(&lines, i) {
            if !out.iter().any(|s| s == name) {
                out.push(name.to_owned());
            }
            i = next;
        } else {
            i += 1;
        }
    }
    out
}

/// `prompt` with every properly fenced known inlined rubric block in its trusted prefix removed,
/// leaving everything at and after the untrusted section boundary verbatim so spoofed fences in
/// repository text can never swallow `SLICE:` or any later section.
#[must_use]
pub fn strip_inlined_blocks(prompt: &str) -> String {
    let (prefix, rest) = trusted_rubric_prefix(prompt);
    let lines: Vec<&str> = prefix.lines().collect();
    let mut kept = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        if let Some((_, next)) = match_closed_fence(&lines, i) {
            i = next;
        } else if let Some(&line) = lines.get(i) {
            kept.push(line);
            i += 1;
        }
    }
    let head = kept.join("\n");
    if rest.is_empty() {
        head
    } else if head.is_empty() {
        rest.to_owned()
    } else {
        format!("{head}\n{rest}")
    }
}

/// Splits a rubric value (one or more fenced inlined blocks or disk-load paragraphs) into
/// individual blocks and joins distinct blocks across `values` in appearance order so merged
/// profiles sharing a rubric (e.g. `sql-queries` across `rust` + `general`) emit each block once.
#[must_use]
pub fn merge_blocks(values: &[&str]) -> String {
    let mut seen: Vec<String> = Vec::new();
    for value in values {
        for block in split_blocks(value) {
            if !block.is_empty() && !seen.contains(&block) {
                seen.push(block);
            }
        }
    }
    seen.join("\n\n")
}

fn split_blocks(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;
    let mut plain: Vec<&str> = Vec::new();
    let flush = |plain: &mut Vec<&str>, out: &mut Vec<String>| {
        let joined = plain.join("\n");
        let trimmed = joined.trim();
        if !trimmed.is_empty() {
            out.push(trimmed.to_owned());
        }
        plain.clear();
    };
    while i < lines.len() {
        if let Some((_, next)) = match_closed_fence(&lines, i) {
            flush(&mut plain, &mut out);
            if let Some(slice) = lines.get(i..next) {
                out.push(slice.join("\n"));
            }
            i = next;
        } else if let Some(&line) = lines.get(i) {
            plain.push(line);
            i += 1;
        }
    }
    flush(&mut plain, &mut out);
    out
}

#[cfg(test)]
#[path = "rubric_inline_proptests.rs"]
mod proptests;
#[cfg(test)]
#[path = "rubric_inline_tests.rs"]
mod tests;
