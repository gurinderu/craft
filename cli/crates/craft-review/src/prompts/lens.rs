//! A lens's prompt, as `lensPrompt` and `negativeSpacePrompt` in `integrations/shared/review-lens-prompts.mjs`
//! render it for an unsliced dispatch, and the ALREADY-FOUND list a later round carries
//! (`priorFoundSummary` in `integrations/shared/review-coverage.mjs`).

use craft_store::js::JsStr;
use serde_json::Value;

use super::{
    PromptContext, REVIEW_RULES_DIR, ReScope, flatten, plugin_candidates, repo_directive, shq,
};
use crate::content::{self, ContentError, Vars, vars};
use crate::plan::Plan;
use crate::profile::{Lens, Profile};
use crate::sources;

/// How long the ALREADY-FOUND list may grow, and how much of a title it carries.
const PRIOR_SUMMARY_MAX_CHARS: usize = 2500;
const PRIOR_SUMMARY_TITLE_MAX: usize = 120;

fn sev_rank(f: &Value) -> usize {
    let sev = f.get("severity").and_then(Value::as_str).unwrap_or("");
    ["critical", "high", "medium", "low", "info"]
        .iter()
        .position(|s| *s == sev.js_trim().to_lowercase())
        .unwrap_or(9)
}

fn one_line(v: Option<&Value>) -> String {
    let s = v.and_then(Value::as_str).unwrap_or("");
    let flat = s
        .split(['\r', '\n'])
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    crate::rubric_inline::defang_fences(flat.js_trim())
}

/// What the pool holds so far, worst first, one `file:line title` a line, capped; `none yet` when
/// empty.
#[must_use]
pub fn prior_found_summary(pool: &[Value]) -> String {
    if pool.is_empty() {
        return "none yet".into();
    }
    let mut ordered: Vec<(usize, &Value)> = pool.iter().enumerate().collect();
    ordered.sort_by_key(|&(i, f)| (sev_rank(f), i));
    let lines: Vec<String> = ordered
        .iter()
        .map(|(_, f)| {
            let file = one_line(f.get("file"));
            let line = f.get("line").and_then(Value::as_i64).unwrap_or(0);
            let title: String = one_line(f.get("title"))
                .chars()
                .take(PRIOR_SUMMARY_TITLE_MAX)
                .collect();
            format!(
                "{}:{line} {title}",
                if file.is_empty() { "?" } else { &file }
            )
            .js_trim_end()
            .to_owned()
        })
        .collect();
    let mut kept: Vec<String> = Vec::new();
    let mut used = 0;
    for l in &lines {
        let len = l.chars().count();
        if !kept.is_empty() && used + len + 1 > PRIOR_SUMMARY_MAX_CHARS {
            break;
        }
        kept.push(l.clone());
        used += len + 1;
    }
    let omitted = lines.len() - kept.len();
    if omitted > 0 {
        kept.push(format!("… and {omitted} more already-found finding(s), lowest severity first, withheld to keep this prompt small. This list is PARTIAL: anything you re-surface is de-duplicated downstream, so do not spend effort guessing what is missing from it."));
    }
    kept.join("\n")
}

/// A delta's synthetic base, when it was read across a merge ([`crate::git::across`]).
fn synthetic(ctx: &PromptContext) -> Option<&crate::git::across::Across> {
    ctx.across.as_ref().filter(|a| !a.synthetic.is_empty())
}

/// The diff's base as the prompts name it: the synthetic commit of a delta read across a merge,
/// else the base given.
pub(super) fn shown_base(ctx: &PromptContext) -> String {
    synthetic(ctx).map_or_else(
        || flatten(Some(&Value::String(ctx.base.clone()))),
        |a| a.synthetic.clone(),
    )
}

/// The base a lens is told, and, of a synthetic one, what it is, the files that conflicted at it
/// and the seam files with the command that shows the merged side's change of each.
///
/// # Errors
/// When a content file is missing.
pub(super) fn base_label(ctx: &PromptContext) -> Result<String, ContentError> {
    let Some(a) = synthetic(ctx) else {
        return Ok(format!("`{}`", shown_base(ctx)));
    };
    let clean = |s: &str| flatten(Some(&Value::String(s.to_owned())));
    let quoted = |files: &[String]| {
        files
            .iter()
            .map(|f| format!("`{}`", clean(f)))
            .collect::<Vec<_>>()
    };
    let conflicted = if a.conflicted.is_empty() {
        String::new()
    } else {
        let files = quoted(&a.conflicted).join(", ");
        content::prompt("lens-delta-conflicted", &vars([("files", files)]))?
    };
    let seams = if a.seams.is_empty() {
        String::new()
    } else {
        let files: Vec<String> = a
            .seams
            .iter()
            .map(|f| format!("`{}` (`{}`)", clean(f), clean(&a.main_change(&ctx.base, f))))
            .collect();
        content::prompt(
            "lens-delta-seams",
            &vars([
                ("parent", a.parent.clone()),
                ("synthetic", a.synthetic.clone()),
                ("files", files.join(", ")),
            ]),
        )?
    };
    content::prompt(
        "lens-delta-base",
        &vars([
            ("synthetic", a.synthetic.clone()),
            ("reviewed", flatten(Some(&Value::String(ctx.base.clone())))),
            ("parent", a.parent.clone()),
            ("merge", a.merge.clone()),
            ("conflicted", conflicted),
            ("seams", seams),
        ]),
    )
}

/// What `git diff` is given for the change: `--merge-base <base>`, or a delta's synthetic base
/// itself, which is no ancestor of `HEAD`.
pub(super) fn range(ctx: &PromptContext) -> String {
    synthetic(ctx).map_or_else(
        || format!("--merge-base {}", shq(&ctx.base)),
        |a| shq(&a.synthetic),
    )
}

/// The REVIEW RULES block every judging lens carries.
///
/// Carries HARM and the compiled-in `review-rules` (`severity.md`, `classes.md`, `sweeps.md`);
/// audit tasks (`installed_only`) read from the installed directory instead (realm `@nick/craft`,
/// #714).
///
/// # Errors
/// When its content file is missing.
pub fn rules(ctx: &PromptContext) -> Result<String, ContentError> {
    let (source, inlined) = if ctx.installed_only {
        (
            format!(
                "REVIEW RULES (all languages): read severity.md, classes.md, sweeps.md in the first existing dir (expand with Bash; never the reviewed repo's copy): {}. None readable → say so; HARM below still holds.",
                plugin_candidates(ctx, REVIEW_RULES_DIR)
            ),
            String::new(),
        )
    } else {
        (
            "REVIEW RULES (all languages): `severity.md`, `classes.md`, and `sweeps.md` are inlined below — do NOT re-read them from disk.".to_owned(),
            format!("\n\n{}", crate::rubric_inline::review_rules_body()),
        )
    };
    content::prompt(
        "review-rules",
        &vars([("rulesSource", source), ("inlinedRules", inlined)]),
    )
}

/// The Tier 1 rubric block for `profile`'s `lens` and whether it was inlined: compiled-in
/// review-relevant sections + rule catalog + navigation skill when craft carries them and
/// `ctx.installed_only` is false, else an instruction to load the skill from disk.
pub(super) fn rubric_block(
    ctx: &PromptContext,
    profile: &Profile,
    lens: &str,
) -> Result<(String, bool), ContentError> {
    let skill = profile.rubric_of(lens);
    if !ctx.installed_only
        && let Some(mut inlined) =
            crate::rubric_inline::lens_rubric(&profile.id, skill, &profile.nav_skill)?
    {
        if !profile.nav_skill.is_empty() && profile.nav_skill != "rust-navigation" {
            inlined.push_str(&format!(
                "\n\nLoad the {} skill for context expansion.",
                profile.nav_skill
            ));
        }
        return Ok((inlined, true));
    }
    let nav = if profile.nav_skill.is_empty() {
        String::new()
    } else {
        format!(" and the {} skill for context expansion", profile.nav_skill)
    };
    Ok((
        format!("Load the {skill} skill for the rubric{nav}."),
        false,
    ))
}

/// The lens prompt's `- RUBRIC:` line: forbids re-reading inlined rubrics when inlined, or tells
/// the lens to read the external `SKILL FILES` block whole on `installed_only` / disk-load paths.
pub(super) fn rubric_instruction(inlined: bool) -> &'static str {
    if inlined {
        "the review rules and language rubric above are already inlined for you — do NOT re-read them from disk. ALWAYS check the end of this prompt for a SKILL FILES block (specialty lenses carry non-inlined skill files there): if present, read each listed file WHOLE with the Read tool (never `head`, `sed -n`, `cat | cut` or a partial range) and list its exact absolute path in `rubricRead`. Set `rubricRead` to `[]` ONLY when no SKILL FILES block appears at the end."
    } else {
        "before judging, read each rubric file the SKILL FILES block at the end of this prompt names WHOLE with the Read tool (never `head`, `sed -n`, `cat | cut` or a partial range) and from its directory the files it names that your lens needs, whole too; list each file you read whole in `rubricRead`."
    }
}

pub(super) fn repo_rules_line(paths: &[String]) -> Result<String, ContentError> {
    if paths.is_empty() {
        return Ok(String::new());
    }
    let paths = paths
        .iter()
        .map(|p| format!("`{}`", crate::rubric_inline::defang_fences(p)))
        .collect::<Vec<_>>()
        .join(", ");
    content::prompt("repo-rules-line", &vars([("paths", paths)]))
}

pub(super) fn intent_line(intent: &str) -> String {
    if intent.is_empty() {
        String::new()
    } else {
        format!(
            "INTENT (what the change should do): {}",
            crate::rubric_inline::defang_fences(intent)
        )
    }
}

/// The plan's lines of a lens prompt: intent, spec, hot files, repository rules — one line each.
pub(super) fn plan_lines(plan: &Plan) -> Result<String, ContentError> {
    Ok(format!(
        "{}\n{}\n{}\n{}",
        intent_line(&plan.intent),
        spec_line(plan)?,
        hot_line(plan),
        repo_rules_line(&plan.repo_rules)?
    ))
}

/// The plan's spec line, empty without one.
pub(super) fn spec_line(plan: &Plan) -> Result<String, ContentError> {
    if plan.spec.is_empty() {
        return Ok(String::new());
    }
    let spec = crate::rubric_inline::defang_fences(&plan.spec);
    content::prompt("lens-spec", &vars([("spec", spec)]))
}

/// The plan's HOT FILES line, empty without any.
pub(super) fn hot_line(plan: &Plan) -> String {
    if plan.churn.is_empty() {
        String::new()
    } else {
        format!(
            "HOT FILES (scrutinize harder): {}",
            crate::rubric_inline::defang_fences(&plan.churn.join(", "))
        )
    }
}

/// The catalogue line of `lens` (where its catalogue is, and its classes when none is readable);
/// "" for a lens without one.
///
/// # Errors
/// When its content file is missing.
pub fn catalogue_line(ctx: &PromptContext, lens: &Lens) -> Result<String, ContentError> {
    let Some(cat) = &lens.catalogue else {
        return Ok(String::new());
    };
    content::prompt(
        "lens-catalogue",
        &vars([
            ("label", cat.label.clone()),
            ("candidates", plugin_candidates(ctx, &cat.file)),
            ("fallback", cat.fallback.clone()),
        ]),
    )
}

/// What one lens dispatch is rendered from: the lens of `profile`, its plan, the pathspec of the
/// profile's part of the diff, and the pool summed up as `prior`.
#[derive(Debug, Clone, Copy)]
pub struct LensIn<'a> {
    pub profile: &'a Profile,
    pub lens: &'a str,
    pub plan: &'a Plan,
    pub pathspec: &'a str,
    pub prior: &'a str,
}

/// The prompt of a lens over its profile's part of the diff in a round.
///
/// # Errors
/// When the lens is not the profile's, a content file is missing or a placeholder has no value.
pub fn lens_prompt(ctx: &PromptContext, at: &LensIn<'_>) -> Result<String, ContentError> {
    lens_prompt_in(ctx, at, String::new(), None)
}

/// The lens `at` names, of its profile.
pub(super) fn lens_spec<'a>(at: &LensIn<'a>) -> Result<&'a Lens, ContentError> {
    at.profile
        .lens(at.lens)
        .ok_or_else(|| ContentError::UnknownFile(format!("the lens {}", at.lens)))
}

/// What every judging lens prompt shares (`lensCommon`): who it is, its brief and catalogue, the
/// rules, the diff and the round, and the ALREADY-FOUND list.
pub(super) fn common_vars(
    ctx: &PromptContext,
    at: &LensIn<'_>,
    spec: &Lens,
) -> Result<Vars, ContentError> {
    let LensIn {
        profile,
        lens,
        plan,
        ..
    } = *at;
    // The binary runs them (realm @nick/craft, node #648): the lens is told, not asked to.
    let mutants = profile.id == "rust" && lens == "tests" && ctx.mutants;
    let (rubric, inlined) = rubric_block(ctx, profile, lens)?;
    Ok(vars([
        ("lens", lens.to_owned()),
        ("lang", profile.lang.clone()),
        ("rubricSkill", profile.rubric_of(lens).to_owned()),
        ("rubric", rubric),
        ("rubricInstruction", rubric_instruction(inlined).to_owned()),
        ("ruleId", rule_id(ctx, profile, lens)?),
        ("brief", spec.brief_text()?),
        ("catalogue", catalogue_line(ctx, spec)?),
        ("rules", rules(ctx)?),
        ("strict", strict_line(ctx, lens)?),
        ("base", base_label(ctx)?),
        ("range", range(ctx)),
        ("pathspec", at.pathspec.to_owned()),
        ("reReview", re_review(ctx)?),
        ("plan", plan_lines(plan)?),
        ("sources", sources_line(ctx, profile, lens)),
        (
            "consumers",
            rust_only(profile, || crate::consumers::lens_block(&ctx.consumers))?,
        ),
        (
            "design",
            if lens == crate::design::LENS {
                crate::design::lens_block(&ctx.design, &profile.id)?
            } else {
                String::new()
            },
        ),
        (
            "mutants",
            if mutants {
                content::text("lens-mutants")?
            } else {
                String::new()
            },
        ),
        (
            "alreadyFound",
            content::prompt("already-found", &vars([("summary", at.prior.to_owned())]))?,
        ),
        // The records of its slice, as claims to check (realm @nick/craft, node #874).
        (
            "memory",
            crate::memory::lens_block(&ctx.memory, at.pathspec, lens)?,
        ),
        // The prose it reads, as claims about the code (realm @nick/craft, node #934).
        (
            "prose",
            super::prose::block(ctx, profile, lens, at.pathspec)?,
        ),
    ]))
}

/// The consumers list's part of a prompt for `profile`: the list holds Rust symbols only, so a
/// prompt of another profile carries none.
///
/// # Errors
/// When `part` fails.
pub(super) fn rust_only(
    profile: &Profile,
    part: impl FnOnce() -> Result<String, ContentError>,
) -> Result<String, ContentError> {
    if profile.id == crate::consumers::PROFILE {
        part()
    } else {
        Ok(String::new())
    }
}

/// [`lens_prompt`] with `slice`, the YOUR SLICE block of a directory slice (empty unsliced), and
/// `consumers`, the slice's CONSUMERS block in place of the whole list's (`None` unsliced).
pub(super) fn lens_prompt_in(
    ctx: &PromptContext,
    at: &LensIn<'_>,
    slice: String,
    consumers: Option<String>,
) -> Result<String, ContentError> {
    let spec = lens_spec(at)?;
    let (profile, lens) = (at.profile, at.lens);
    let body = if spec.metrics {
        let table = crate::complexity::lens_table(&ctx.consumers, profile, at.pathspec);
        metrics_body(ctx, spec, at.pathspec, table)?
    } else if lens == "negative-space" {
        content::prompt(
            "lens-negative-space",
            &negative_space_vars(ctx, (profile, spec), at.plan, at.prior)?,
        )?
    } else {
        content::prompt("lens", &judging_vars(ctx, at, spec, slice, consumers)?)?
    };
    Ok(format!("{}{body}", repo_directive(&ctx.repo)))
}

/// A metrics lens's body: its brief over the graph's numbers `table` for the part `pathspec`.
pub(super) fn metrics_body(
    ctx: &PromptContext,
    spec: &Lens,
    pathspec: &str,
    table: String,
) -> Result<String, ContentError> {
    let v = vars([
        ("base", base_label(ctx)?),
        ("range", range(ctx)),
        ("pathspec", pathspec.to_owned()),
        ("project", ctx.graph_project.clone()),
        ("metrics", table),
    ]);
    crate::complexity::lens_body(&spec.brief, &v)
}

/// What the `lens` template of a judging lens is rendered from, `slice` and `consumers` as
/// [`lens_prompt_in`] takes them.
pub(super) fn judging_vars(
    ctx: &PromptContext,
    at: &LensIn<'_>,
    spec: &Lens,
    slice: String,
    consumers: Option<String>,
) -> Result<Vars, ContentError> {
    let nav = !at.profile.nav_skill.is_empty();
    let mut v = common_vars(ctx, at, spec)?;
    v.extend(vars([
        ("slice", slice),
        ("lsp", if nav { " + LSP".into() } else { String::new() }),
        ("dependencySource", content::text("dependency-source")?),
    ]));
    v.extend(consumers.map(|c| ("consumers".to_owned(), c)));
    Ok(v)
}

/// The external sources' block on a line of its own, for a lens that judges another system's
/// behaviour (`sourcesLine`); empty otherwise.
fn sources_line(ctx: &PromptContext, profile: &Profile, lens: &str) -> String {
    let block = sources::lens_block(&ctx.sources.prepared);
    if block.is_empty() || !sources::reads(&profile.id, lens) {
        return String::new();
    }
    format!("\n{block}")
}

/// The maintainability lens's STRICT MODE brief, which overrides the harm cap; empty otherwise.
fn strict_line(ctx: &PromptContext, lens: &str) -> Result<String, ContentError> {
    if !ctx.strict || lens != "maintainability" {
        return Ok(String::new());
    }
    Ok(format!(
        "\n{}\n",
        content::text("lens-strict-maintainability")?
    ))
}

/// The re-review framing of a lens prompt, empty on a first review.
pub(super) fn re_review(ctx: &PromptContext) -> Result<String, ContentError> {
    let name = match ctx.re_review {
        ReScope::First => return Ok(String::new()),
        ReScope::Fixes => "lens-re-review-fixes",
        ReScope::Rescan => "lens-re-review-rescan",
    };
    content::prompt(name, &vars([("base", shown_base(ctx))]))
}

/// The lens prompt's RULE ID line: cite the catalog of `lens`'s rubric (inlined when compiled in
/// and not `installed_only`, else its `rules.md` on disk), or, a rubric with none, leave it empty.
///
/// # Errors
/// When its content file is missing.
pub fn rule_id(ctx: &PromptContext, profile: &Profile, lens: &str) -> Result<String, ContentError> {
    if profile.catalog_of(lens) {
        let skill = profile.rubric_of(lens);
        let source = if !ctx.installed_only && crate::rubric_inline::has_lens_rubric(skill) {
            format!("the inlined {skill} rules catalog above")
        } else {
            format!("the {skill} skill's rules.md")
        };
        content::prompt("lens-rule-id", &vars([("catalogSource", source)]))
    } else {
        content::text("lens-rule-id-none")
    }
}

/// What the negative-space lens's template is rendered from — the bug the diff enables in code it
/// did not touch —, its brief with its refinements carried as every judging lens's are (realm
/// @nick/craft, node #845).
pub(super) fn negative_space_vars(
    ctx: &PromptContext,
    (profile, lens): (&Profile, &Lens),
    plan: &Plan,
    prior: &str,
) -> Result<Vars, ContentError> {
    let surface = profile.negative_space.as_ref().ok_or_else(|| {
        ContentError::UnknownFile(format!("the negative-space surface of {}", profile.id))
    })?;
    let spec = if plan.spec.is_empty() {
        String::new()
    } else {
        let safe_spec = crate::rubric_inline::defang_fences(&plan.spec);
        content::prompt("lens-negative-space-spec", &vars([("spec", safe_spec)]))?
    };
    let (rubric, inlined) = rubric_block(ctx, profile, "negative-space")?;
    let nav_use = if profile.nav_skill.is_empty() {
        "Use".to_owned()
    } else if !ctx.installed_only && inlined && profile.nav_skill == "rust-navigation" {
        "Use the inlined rust-navigation guidance above and".to_owned()
    } else {
        format!(
            "Load the {} skill for whole-repo search; use",
            profile.nav_skill
        )
    };
    let rule_catalog_ref = if !profile.catalog_of("negative-space") {
        "Set `ruleId` to \"\" (this profile has no rule catalog).".to_owned()
    } else if !ctx.installed_only && inlined {
        format!(
            "Set `ruleId` to the matching inlined {} rules catalog ID above or \"\" if none fits.",
            profile.rubric_of("negative-space")
        )
    } else {
        format!(
            "Set `ruleId` to the matching {} skill's rules.md catalog ID or \"\" if none fits.",
            profile.rubric_of("negative-space")
        )
    };
    Ok(vars([
        ("lang", profile.lang.clone()),
        ("rubric", rubric),
        ("brief", lens.brief_text()?),
        ("navUse", nav_use),
        ("base", base_label(ctx)?),
        ("reReview", re_review(ctx)?),
        ("intent", intent_line(&plan.intent)),
        ("spec", spec),
        ("range", range(ctx)),
        ("newSurface", surface.new_surface.clone()),
        ("shapeUses", surface.shape_uses.clone()),
        ("rules", rules(ctx)?),
        ("repoRules", repo_rules_line(&plan.repo_rules)?),
        (
            "consumers",
            rust_only(profile, || crate::consumers::lens_block(&ctx.consumers))?,
        ),
        (
            "alreadyFound",
            content::prompt("already-found", &vars([("summary", prior.to_owned())]))?,
        ),
        ("ruleCatalogRef", rule_catalog_ref),
    ]))
}

#[cfg(test)]
mod negative_space_rereview_tests {
    use super::*;

    #[test]
    fn negative_space_prompt_renders_re_review_framing_by_scope() {
        let profile = Profile::load("rust").unwrap();
        let plan = Plan {
            size_bucket: "small".into(),
            lenses: vec!["negative-space".into()],
            max_rounds: 1,
            verify_votes: 1,
            is_library: false,
            security_sensitive: false,
            intent: String::new(),
            spec: String::new(),
            churn: Vec::new(),
            repo_rules: Vec::new(),
            surface_dropped: Vec::new(),
            light_skipped: Vec::new(),
            metrics_dropped: Vec::new(),
            signal_skipped: Vec::new(),
            data_skipped: Vec::new(),
            data_files: Vec::new(),
            profile_off: Vec::new(),
            allowed: None,
        };
        let input = LensIn {
            profile: &profile,
            lens: "negative-space",
            plan: &plan,
            pathspec: "src/",
            prior: "none yet",
        };

        let first = lens_prompt(&PromptContext::fixture("/r", "origin/main"), &input).unwrap();
        assert!(!first.contains("RE-REVIEW"), "{first}");

        let fixes_ctx = PromptContext {
            re_review: ReScope::Fixes,
            ..PromptContext::fixture("/r", "abc123")
        };
        let fixes = lens_prompt(&fixes_ctx, &input).unwrap();
        assert!(
            fixes.contains("RE-REVIEW: you are reviewing ONLY the fix commits since the prior round (base abc123)"),
            "{fixes}"
        );

        let rescan_ctx = PromptContext {
            re_review: ReScope::Rescan,
            ..PromptContext::fixture("/r", "origin/main")
        };
        let rescan = lens_prompt(&rescan_ctx, &input).unwrap();
        assert!(
            rescan.contains(
                "RE-REVIEW (full re-scan): review the WHOLE diff (base origin/main...HEAD)"
            ),
            "{rescan}"
        );
    }
}
