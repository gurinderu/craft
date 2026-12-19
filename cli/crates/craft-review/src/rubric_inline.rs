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
const RUST_REVIEW_FP: &str = skill_file!("rust-review/fp-rules.md");
const RUST_NAV_SKILL: &str = skill_file!("rust-navigation/SKILL.md");
const NIX_REVIEW_SKILL: &str = skill_file!("nix-review/SKILL.md");
const NIX_REVIEW_RULES: &str = skill_file!("nix-review/rules.md");
const SQL_REVIEW_SKILL: &str = skill_file!("sql-review/SKILL.md");
const SQL_REVIEW_RULES: &str = skill_file!("sql-review/rules.md");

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
                &format!("{core}\n\n{}", RUST_REVIEW_RULES.trim()),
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

/// The known rubric names properly fenced in `prompt`, in appearance order, each once.
#[must_use]
pub fn inlined_skills(prompt: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lines: Vec<&str> = prompt.lines().collect();
    let mut i = 0;
    while let Some(&line) = lines.get(i) {
        if let Some(name) = open_name(line) {
            let close = format!("{INLINED_CLOSE_PREFIX}{name}{FENCE_SUFFIX}");
            if let Some(rel) = lines
                .get(i + 1..)
                .and_then(|tail| tail.iter().position(|l| *l == close))
            {
                if !out.iter().any(|s| s == name) {
                    out.push(name.to_owned());
                }
                i += rel + 2;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// `prompt` with every properly fenced known inlined rubric block removed, so external skill
/// scanners only inspect non-inlined prompt text.
#[must_use]
pub fn strip_inlined_blocks(prompt: &str) -> String {
    let lines: Vec<&str> = prompt.lines().collect();
    let mut kept = Vec::with_capacity(lines.len());
    let mut i = 0;
    while let Some(&line) = lines.get(i) {
        if let Some(name) = open_name(line) {
            let close = format!("{INLINED_CLOSE_PREFIX}{name}{FENCE_SUFFIX}");
            if let Some(rel) = lines
                .get(i + 1..)
                .and_then(|tail| tail.iter().position(|l| *l == close))
            {
                i += rel + 2;
                continue;
            }
        }
        kept.push(line);
        i += 1;
    }
    kept.join("\n")
}

#[cfg(test)]
#[path = "rubric_inline_tests.rs"]
mod tests;
