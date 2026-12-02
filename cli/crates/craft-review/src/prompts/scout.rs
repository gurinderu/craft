//! The scout's prompt (`scoutPrompt` in `integrations/shared/review-lens-prompts.mjs`) and the dedup pass's
//! (`dedupModelGroups` in `integrations/shared/review-dedup.mjs`).

use serde_json::Value;

use super::{PromptContext, flatten, repo_directive, shq};
use crate::content::{self, ContentError, vars};
use crate::plan::REPO_RULES_MAX;
use crate::profile::Profile;

/// How much of a finding's `why` the dedup listing carries.
const DEDUP_WHY_MAX: usize = 160;

/// The scout's prompt for `profile`'s part `files` of the diff: classify it and pick the lenses,
/// without reviewing it. A part whose size the binary sets from its `changed_lines` is told it
/// ([`crate::size::told`]; realm @nick/craft, node #655); otherwise — a runbook, or lines git could
/// not count — the scout names it.
///
/// # Errors
/// When a content file is missing or a placeholder has no value.
pub fn scout_prompt(
    ctx: &PromptContext,
    profile: &Profile,
    files: &[String],
    changed_lines: Option<u64>,
) -> Result<String, ContentError> {
    let globs = profile.pathspec(files);
    let stat_range = format!("{}...HEAD", shq(&ctx.base));
    let size_step = match crate::size::told(&profile.id, changed_lines) {
        Some(n) => content::prompt(
            "scout-size-counted",
            &vars([
                ("statRange", stat_range),
                ("globs", globs.clone()),
                ("lines", n.to_string()),
                ("size", crate::size::bucket(n).into()),
            ]),
        )?,
        None => content::prompt(
            "scout-size-ask",
            &vars([("statRange", stat_range), ("globs", globs.clone())]),
        )?,
    };
    let json = |v: Vec<String>| serde_json::to_string(&v).unwrap_or_default();
    // The scout chooses among the lenses the reviewer's allowed list names alone (realm
    // @nick/craft, node #844).
    let allowed = |l: &&crate::profile::Lens| {
        crate::composition::allow::admits(ctx.allowed.as_ref(), &profile.id, &l.id)
    };
    let roster = profile.lenses.iter().filter(allowed);
    let (minimum, safety_pick) = small_pick(ctx, profile, roster.clone().count())?;
    let is_library = if profile.uses_library {
        "true if this is a published library (has `[lib]`/looks publishable) — best effort."
    } else {
        "always false (not applicable to this language)."
    };
    let body = content::prompt(
        "scout",
        &vars([
            ("lang", profile.lang.clone()),
            ("scope", scope_line(ctx)?),
            ("base", format!("`{}`", flatten(Some(&Value::String(ctx.base.clone()))))),
            ("globs", globs),
            ("sizeStep", size_step),
            ("lenses", json(roster.clone().map(|l| l.id.clone()).collect())),
            ("minimum", minimum),
            ("safetyPick", safety_pick),
            ("securityHints", profile.security_hints.clone()),
            ("conditionalLenses", json(roster.filter(|l| l.conditional).map(|l| l.id.clone()).collect())),
            ("scoutRules", content::text(&profile.scout_rules)?),
            ("strict", strict_line(ctx)?),
            ("isLibrary", is_library.into()),
            ("intent", "infer the change's purpose from the diff and any PR/commit messages; empty string if unclear.".into()),
            ("repoRulesStep", content::prompt("scout-repo-rules", &vars([("max", REPO_RULES_MAX.to_string())]))?),
        ]),
    )?;
    Ok(format!("{}{body}", repo_directive(&ctx.repo)))
}

/// What a small change's pick holds at least, of `listed` lenses the scout is shown, and the
/// instruction to include the profile's safety lens: two and the lens, unless the reviewer's
/// allowed list (realm @nick/craft, node #844) holds fewer or does not name it.
fn small_pick(
    ctx: &PromptContext,
    profile: &Profile,
    listed: usize,
) -> Result<(String, String), ContentError> {
    let applied = ctx.allowed.as_ref().filter(|a| !a.widened);
    let minimum = applied.map_or(2, |_| listed.min(2));
    let safety = applied.is_none_or(|a| a.names(&profile.id, &profile.safety_lens));
    let pick = if safety {
        content::prompt(
            "scout-safety-pick",
            &vars([
                ("safetyLens", profile.safety_lens.clone()),
                ("securityHints", profile.security_hints.clone()),
            ]),
        )?
    } else {
        String::new()
    };
    Ok((minimum.to_string(), pick))
}

/// The scout's SCOPE line under a scope (`path`), naming the directory it reviews; empty
/// otherwise.
fn scope_line(ctx: &PromptContext) -> Result<String, ContentError> {
    let Some(scope) = ctx.scope.as_deref() else {
        return Ok(String::new());
    };
    let dir = flatten(Some(&Value::String(scope.to_owned())));
    let line = content::prompt("scout-scope", &vars([("dir", dir), ("quoted", shq(scope))]))?;
    Ok(format!("\n\n{line}"))
}

/// The scout's STRICT MODE line, which makes it always pick `maintainability`; empty otherwise.
fn strict_line(ctx: &PromptContext) -> Result<String, ContentError> {
    if !ctx.strict {
        return Ok(String::new());
    }
    Ok(format!("\n   {}", content::text("scout-strict")?))
}

fn field<'a>(f: &'a Value, k: &str) -> &'a str {
    f.get(k).and_then(Value::as_str).unwrap_or("")
}

/// The dedup pass's prompt over `pool`, each finding listed by its index.
///
/// # Errors
/// When a content file is missing or a placeholder has no value.
pub fn dedup_prompt(ctx: &PromptContext, pool: &[Value]) -> Result<String, ContentError> {
    let listing = pool
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let file = field(f, "file");
            let line = f.get("line").and_then(Value::as_i64).unwrap_or(0);
            let why: String = field(f, "why").chars().take(DEDUP_WHY_MAX).collect();
            format!(
                "{i}. {}:{line} [{}] ({}) {} — {why}",
                if file.is_empty() { "?" } else { file },
                field(f, "severity"),
                field(f, "source"),
                field(f, "title"),
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let body = content::prompt("dedup", &vars([("listing", listing)]))?;
    Ok(format!("{}{body}", repo_directive(&ctx.repo)))
}
