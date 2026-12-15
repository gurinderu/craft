//! A dimension's prompt (realm @nick/craft, node #774), rendered from its own
//! `content/prompts/audit-dimension-<name>.md` with the scope it judges — every audited file, by
//! profile and by directory, bounded —, the review rules and harm cap with the audit's own line on
//! a broken repository rule ([`super::rules`]), and what the code graph says
//! to it ([`crate::dimensions::graph::block`]) or what the binary read of a Rust track; its answer
//! schema, the lens's with a required `evidence` beside; and the note a verifier of an unused-crate
//! candidate is given.

use craft_review::content::{ContentError, render, vars};
use craft_review::prompts::{self, PromptContext};
use serde_json::{Value, json};

use crate::state::AuditState;

macro_rules! dimension_templates {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"), "/../../../content/prompts/audit-dimension-", $name, ".md"
        )))),*]
    };
}

/// Each dimension's template, by name.
const TEMPLATES: &[(&str, &str)] = dimension_templates![
    "architecture",
    "dead-code",
    "duplication",
    "test-health",
    "rust-security",
    "rust-miri",
    "rust-semver",
    "rust-build-matrix",
    "rust-deps",
    "rust-unused-crates",
    "rust-crate-decomposition",
    "rust-tests-cov",
    "rust-contracts",
];

/// Whether this craft ships dimension `name`: a run started under another may have selected one it
/// no longer does.
#[must_use]
pub fn ships(name: &str) -> bool {
    TEMPLATES.iter().any(|(n, _)| *n == name)
}

/// What a dimension that runs on one of craft's specialist agents is told of that agent's own steps,
/// written for a review of a diff by hand: a diff to take, CI to read, a gate, a verdict.
const AGENT_NOTE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../content/prompts/audit-dimension-agent.md"
));

/// What a verifier holding an unused-crate candidate is told.
const VERIFY_UNUSED: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../content/prompts/audit-verify-unused.md"
));

/// The note of a verifier holding an unused-crate candidate.
#[must_use]
pub fn verify_unused_note() -> &'static str {
    craft_review::content::content_text(VERIFY_UNUSED)
}

/// The prompt of dimension `name` over the run `s`.
///
/// # Errors
/// When a content file is missing, the dimension has no template, or a placeholder has no value.
pub fn dimension_prompt(
    ctx: &PromptContext,
    s: &AuditState,
    name: &str,
) -> Result<String, ContentError> {
    let d = s.dimensions.clone().unwrap_or_default();
    let graph = crate::dimensions::graph::block(&d, name);
    let facts = crate::dimensions::graph::fact_block(&d, name);
    rendered(ctx, name, super::scope::scope(s), graph, facts)
}

/// What dimension `name`'s prompt holds of craft's own: its template and the review rules, without
/// the scope, the code graph's part or the facts read of the project.
///
/// # Errors
/// As [`dimension_prompt`].
pub fn dimension_own(ctx: &PromptContext, name: &str) -> Result<String, ContentError> {
    rendered(ctx, name, String::new(), String::new(), String::new())
}

fn rendered(
    ctx: &PromptContext,
    name: &str,
    scope: String,
    graph: String,
    facts: String,
) -> Result<String, ContentError> {
    let template = TEMPLATES
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, t)| *t)
        .ok_or_else(|| ContentError::UnknownFile(format!("audit-dimension-{name}.md")))?;
    let body = render(
        template,
        &vars([
            ("scope", scope),
            ("rules", super::rules(ctx)?),
            ("graph", graph),
            ("facts", facts),
        ]),
    )?;
    Ok(format!(
        "{}{}{body}",
        prompts::work_directive(&ctx.repo, "audit"),
        agent_note(name)?
    ))
}

/// The note of dimension `name` on its agent's own steps, "" when it runs on the host's task agent.
fn agent_note(name: &str) -> Result<String, ContentError> {
    let token = crate::dimensions::spec(name)
        .and_then(|d| d.agent)
        .and_then(|a| serde_json::to_value(a).ok())
        .and_then(|v| v.as_str().map(str::to_owned));
    match token {
        Some(agent) => Ok(format!(
            "{}\n\n",
            render(AGENT_NOTE, &vars([("agent", agent)]))?
        )),
        None => Ok(String::new()),
    }
}

/// The answer schema of a dimension: the lens's, with `evidence` required.
///
/// # Errors
/// When the lens schema cannot be read.
pub fn dimension_schema() -> Result<Value, ContentError> {
    let mut schema = super::lens_schema()?;
    if let Some(props) = schema.get_mut("properties").and_then(Value::as_object_mut) {
        props.insert(
            "evidence".into(),
            json!({
                "type": "string",
                "description": "what you read (files, directories, the code graph's part when given) and what you ran (each command), so the audit can tell a dimension that looked from one that did not; never blank"
            }),
        );
    }
    if let Some(req) = schema.get_mut("required").and_then(Value::as_array_mut) {
        req.push(json!("evidence"));
    }
    Ok(schema)
}
