//! The audit's prompts: a lens over a batch of whole files, rendered from
//! `content/prompts/audit-lens.md` with the review's own parts — the lens's brief and catalogue,
//! the review rules and harm cap, the rule-id line, the dependency-source note — and the review's
//! batch verifier ([`craft_review::prompts::batch_verify_prompt`]), the gate's tool seeds named to
//! both as the review names them; each written with the skill
//! files it names and the note on saying it could not look, as the review writes its tasks.

use craft_review::content::{self, ContentError, render, vars};
use craft_review::profile::{Lens, Profile};
use craft_review::prompts::{self, PromptContext};
use serde_json::Value;

use crate::batch::Tracked;
use crate::state::{AuditState, Task};

mod dimension;
pub mod root;
pub(crate) mod rubric;
mod scope;
pub(crate) mod task;

pub use dimension::{dimension_own, dimension_prompt, dimension_schema, ships, verify_unused_note};

const LENS: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../content/prompts/audit-lens.md"
));

const REPO_RULE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../content/prompts/audit-repo-rule.md"
));

/// The review rules and harm cap every judging prompt of an audit carries, with the audit's own
/// line: a broken form rule of the repository at most Medium, any other judged as usual (realm
/// @nick/craft, node #876).
///
/// # Errors
/// When the review rules' content file is missing.
pub(crate) fn rules(ctx: &PromptContext) -> Result<String, ContentError> {
    Ok(format!(
        "{}\n{}",
        prompts::rules(ctx)?.trim_end(),
        content::content_text(REPO_RULE)
    ))
}

/// What every prompt of the run is rendered with: its repository and where craft's files are.
#[must_use]
pub fn context(s: &AuditState) -> PromptContext {
    PromptContext {
        repo: s.cwd.display().to_string(),
        craft_root: s.args.craft_root.clone(),
        craft_version: Some(s.args.craft_version.clone()).filter(|v| !v.is_empty()),
        installed_only: true,
        ..PromptContext::default()
    }
}

/// What the gate's tools already reported in a lens's files, as the review's lenses are told the
/// pool so far; '' when they reported nothing there.
fn already_found(seeds: &[&Value]) -> Result<String, ContentError> {
    if seeds.is_empty() {
        return Ok(String::new());
    }
    let owned: Vec<Value> = seeds.iter().map(|&f| f.clone()).collect();
    let summary = prompts::prior_found_summary(&owned);
    Ok(format!(
        "\n{}",
        content::prompt("already-found", &vars([("summary", summary)]))?.trim_end()
    ))
}

/// The prompt of `profile`'s lens `lens` over `files`, read whole, told the gate's `seeds` in them.
///
/// # Errors
/// When a content file is missing or a placeholder has no value.
pub fn lens_prompt(
    ctx: &PromptContext,
    profile: &Profile,
    lens: &Lens,
    files: &[Tracked],
    seeds: &[&Value],
) -> Result<String, ContentError> {
    let nav = !profile.nav_skill.is_empty();
    let listed: Vec<String> = files
        .iter()
        .map(|f| format!("- `{}` ({} bytes)", f.path, f.bytes))
        .collect();
    let bytes: u64 = files.iter().map(|f| f.bytes).sum();
    let body = render(
        LENS,
        &vars([
            ("lens", lens.id.clone()),
            ("lang", profile.lang.clone()),
            ("rubricSkill", profile.rubric_of(&lens.id).to_owned()),
            (
                "navLoad",
                if nav {
                    format!(" and the {} skill for context expansion", profile.nav_skill)
                } else {
                    String::new()
                },
            ),
            ("brief", lens.brief_text()?),
            ("catalogue", prompts::catalogue_line(ctx, lens)?),
            ("rules", rules(ctx)?),
            ("count", files.len().to_string()),
            ("bytes", bytes.to_string()),
            ("files", listed.join("\n")),
            ("lsp", if nav { " + LSP".into() } else { String::new() }),
            ("dependencySource", content::text("dependency-source")?),
            ("ruleId", prompts::rule_id(ctx, profile, &lens.id)?),
            ("alreadyFound", already_found(seeds)?),
        ]),
    )?;
    Ok(format!(
        "{}{body}",
        prompts::work_directive(&ctx.repo, "audit")
    ))
}

/// The answer schema of a lens.
///
/// # Errors
/// When the schema cannot be read.
pub fn lens_schema() -> Result<Value, ContentError> {
    content::schema("findings")
}

/// The prompt of the verifier of `profile`'s findings `group`, each judged on its own, told to try
/// hard to refute an unused-crate candidate it holds; told how
/// the gate invoked its tools (`gate`, its profile's provenance) when the group holds a tool's
/// seed, which it repeats by running that tool again as the review's verifier does; '' none.
///
/// # Errors
/// When a content file is missing or a placeholder has no value.
pub fn verify_prompt(
    ctx: &PromptContext,
    profile: &Profile,
    group: &[&Value],
    gate: &str,
) -> Result<String, ContentError> {
    let mut body = prompts::batch_verify_prompt(ctx, profile, group)?;
    if group.iter().any(|f| crate::pool::candidate(f)) {
        body = format!("{body}\n{}\n", verify_unused_note());
    }
    if gate.is_empty() {
        return Ok(body);
    }
    let said = content::prompt("verify-gate", &vars([("provenance", gate.to_owned())]))?;
    Ok(format!("{body}\n{}\n", said.trim_end()))
}

/// What the verifier prompt of `group` holds of craft's own: [`verify_prompt`]'s, each finding
/// kept only by its source, so no prose a lens wrote names a rubric.
///
/// # Errors
/// As [`verify_prompt`].
pub fn verify_own(
    ctx: &PromptContext,
    profile: &Profile,
    group: &[&Value],
    gate: &str,
) -> Result<String, ContentError> {
    let bare: Vec<Value> = group
        .iter()
        .map(|f| serde_json::json!({"source": f.get("source").cloned().unwrap_or_default()}))
        .collect();
    let bare: Vec<&Value> = bare.iter().collect();
    verify_prompt(ctx, profile, &bare, gate)
}

/// The answer schema of a verifier.
///
/// # Errors
/// When the schema cannot be read.
pub fn verify_schema() -> Result<Value, ContentError> {
    let mut schema = content::schema("batch-verdict")?;
    if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        props.insert("rubricRead".into(), serde_json::json!({
            "type": "array", "items": {"type": "string"},
            "description": "absolute paths of every installed rubric and related rule read whole"
        }));
    }
    Ok(schema)
}

/// A task's prompt as its file holds it: its text (a retry's with why its last answer was
/// refused), the skill files it names — a lens's with what of them is not its own —, and the note
/// on saying it could not look.
///
/// # Errors
/// When the note's content file is missing.
pub fn written(_ctx: &PromptContext, task: &Task) -> Result<String, ContentError> {
    let skills = rubric::block(&task.marks);
    let scope = if matches!(task.kind, crate::kind::AuditKind::Lens { .. }) && !skills.is_empty() {
        craft_review::prompts::skills::lens_scope()?
    } else {
        String::new()
    };
    Ok(format!(
        "{}{skills}{scope}{}",
        task.prompt_text(),
        craft_review::blocked::note(&task.schema)?
    ))
}

#[cfg(test)]
mod tests;
