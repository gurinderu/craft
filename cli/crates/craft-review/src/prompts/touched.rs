//! The prompt of the agent that says which open findings the fix commits could have touched (realm
//! @nick/craft, node #1067): the findings and the change as one JSON block of quoted data.

use serde_json::{Value, json};

use super::{PromptContext, repo_directive};
use crate::content::{self, ContentError, vars};

/// The prompt asking of `findings`, each the object the question shows of it, whether the change
/// `delta` could have touched them; the change one string per line, so it reads as a diff.
///
/// # Errors
/// When the template is missing or a placeholder has no value.
pub fn touched_prompt(
    ctx: &PromptContext,
    findings: &[Value],
    delta: &str,
) -> Result<String, ContentError> {
    let lines: Vec<&str> = delta.lines().collect();
    let asked = format!("{:#}", json!({"findings": findings, "delta": lines}));
    let body = content::prompt(
        "touched",
        &vars([("asked", crate::rubric_inline::defang_fences(&asked))]),
    )?;
    Ok(format!("{}{body}", repo_directive(&ctx.repo)))
}
