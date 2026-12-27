//! Whether each judging lens read its rubric: a lens answers `rubricRead`, the files it read whole
//! with the Read tool. Rubrics compiled into craft and inlined directly into the prompt are already
//! delivered and need no disk read. A lens whose prompt still points it at an external specialty
//! skill or rubric file (in `SKILL FILES:`) and whose answer names none may have judged without it —
//! a partial `head` or no read at all — and the report names it as degraded; the verdict stands,
//! since what it found is still verified. A metrics lens judges from the graph's numbers alone and
//! is not asked, and a lens shown no skill file — the plugin root unknown — is named once, by the
//! report's note on the skills no path was found for, not again here.

use serde_json::Value;

use crate::profile::Profile;
use crate::prompts::PromptContext;
use crate::prompts::skills::{Found, found, rel};
use crate::state::{Task, TaskKind, TaskState};

/// The answer's field.
pub const FIELD: &str = "rubricRead";

/// Whether the path `read` is of the file `shown`: a `SKILL.md` for a skill, that very file for a
/// rubric file of one (`rust-review/unsafe.md`). A topic its prompt names as a skill was read, too,
/// by a lens that answered while the plugin still held that skill, before the run was resumed.
fn is_of(read: &str, shown: &Found) -> bool {
    let read = read.trim().replace('\\', "/");
    if !shown.name.contains('/') {
        return read.ends_with("SKILL.md");
    }
    read.ends_with(&shown.name)
        || shown.said != shown.name && read.ends_with(&format!("/{}", rel(&shown.said)))
}

/// Whether `answer` names a file it read whole that its prompt `shown` it.
fn read_one(answer: &Value, shown: &[Found]) -> bool {
    let read = answer.get(FIELD).and_then(Value::as_array);
    read.into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .any(|p| shown.iter().any(|f| is_of(p, f)))
}

/// Whether the answered lens `task` was shown a skill file and named none it read whole; false for
/// a task of another kind, unanswered, or a metrics lens, which is not asked.
#[must_use]
pub fn judged_without(ctx: &PromptContext, task: &Task, profiles: &[Profile]) -> bool {
    if task.state != TaskState::Answered {
        return false;
    }
    let (TaskKind::Lens { profile, lens, .. } | TaskKind::CriticLens { profile, lens, .. }) =
        &task.kind
    else {
        return false;
    };
    let metrics = profiles
        .iter()
        .any(|p| &p.id == profile && p.metrics_only(lens));
    if metrics {
        return false;
    }
    let shown = found(ctx, &task.prompt);
    !shown.is_empty() && !task.answer.as_ref().is_some_and(|a| read_one(a, &shown))
}

/// The degraded note naming the answered lenses among `tasks` that read no rubric file whole;
/// `None` when each did.
#[must_use]
pub fn unread(ctx: &PromptContext, tasks: &[Task], profiles: &[Profile]) -> Option<String> {
    let names: Vec<String> = tasks
        .iter()
        .filter(|t| judged_without(ctx, t, profiles))
        .map(|t| t.label.clone())
        .collect();
    (!names.is_empty()).then(|| {
        format!(
            "{} lens task(s) named no rubric file they read whole (`{FIELD}`), so they may have \
             judged without their rubric: {}",
            names.len(),
            names.join(" · ")
        )
    })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::{Found, judged_without, read_one};
    use crate::plan::Plan;
    use crate::profile::Profile;
    use crate::prompts::{LensIn, PromptContext, lens_prompt};
    use crate::state::{Task, TaskKind, TaskState};

    fn answered_lens(lens: &str, prompt: String, rubric_read: &[&str]) -> Task {
        let mut t = Task::new(
            lens.into(),
            lens.into(),
            prompt,
            crate::agent::Model::Opus,
            json!({}),
            TaskKind::Lens {
                profile: "rust".into(),
                lens: lens.into(),
                round: 1,
                slice: None,
                with: Vec::new(),
            },
        );
        t.state = TaskState::Answered;
        t.answer = Some(json!({"lens": lens, "findings": [], "rubricRead": rubric_read}));
        t
    }

    /// The file going by `name` as a prompt naming it `said` is shown it.
    fn shown(said: &str, name: &str) -> [Found; 1] {
        [Found {
            said: said.into(),
            name: name.into(),
            file: Path::new("/p/skills").join(name),
        }]
    }

    #[test]
    fn a_topic_named_as_a_skill_counts_as_read_by_its_file_or_that_skills_own() {
        let topic = shown("rust-unsafe", "rust-review/unsafe.md");
        let read = |p: &str| json!({"rubricRead": [p]});
        for own in [
            "/new/skills/rust-review/unsafe.md",
            "/old/skills/rust-unsafe/SKILL.md",
            r"C:\old\skills\rust-unsafe\SKILL.md",
        ] {
            assert!(read_one(&read(own), &topic), "{own}");
        }
        for other in [
            "/new/skills/rust-review/SKILL.md",
            "/new/skills/rust-review/traits.md",
            "/house/skills/not-rust-unsafe/SKILL.md",
            "/old/skills/rust-unsafe/ffi.md",
        ] {
            assert!(!read_one(&read(other), &topic), "{other}");
        }
    }

    #[test]
    fn only_a_file_the_prompt_shows_read_whole_counts() {
        let skill = shown("rust-review", "rust-review");
        let file = shown("rust-review/unsafe.md", "rust-review/unsafe.md");
        let read = |p: &str| json!({"rubricRead": [p]});
        assert!(read_one(&read("/p/skills/rust-review/SKILL.md"), &skill));
        assert!(!read_one(&read("/p/skills/rust-review/rules.md"), &skill));
        assert!(read_one(&read("/p/skills/rust-review/unsafe.md"), &file));
        assert!(read_one(&read(r"C:\p\skills\rust-review\unsafe.md"), &file));
        for other in ["rust-review/SKILL.md", "rust-review/traits.md"] {
            assert!(!read_one(&read(&format!("/p/skills/{other}")), &file));
        }
        for shown in [&skill, &file] {
            assert!(!read_one(&json!({"rubricRead": []}), shown));
            assert!(!read_one(&json!({"findings": []}), shown));
        }
    }

    #[test]
    fn inlined_rubric_needs_no_disk_read_while_external_specialty_skill_still_requires_it() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../integrations/claude-code");
        let ctx = PromptContext {
            craft_root: Some(root.display().to_string()),
            ..PromptContext::fixture("/work/repo", "origin/main")
        };
        let rust = Profile::load("rust").unwrap();
        let profiles = [rust.clone()];
        let plan: Plan = serde_json::from_value(json!({
            "sizeBucket": "small", "lenses": ["correctness", "safety"], "maxRounds": 1,
            "verifyVotes": 1, "isLibrary": false, "securitySensitive": false, "intent": "",
            "spec": "", "churn": [], "repoRules": [], "surfaceDropped": [], "lightSkipped": []
        }))
        .unwrap();
        let pathspec = rust.pathspec(&[]);
        let render = |lens: &str| {
            lens_prompt(
                &ctx,
                &LensIn {
                    profile: &rust,
                    lens,
                    plan: &plan,
                    pathspec: &pathspec,
                    prior: "none yet",
                },
            )
            .unwrap()
        };

        // `correctness` has all rubrics inlined and no external specialty skill.
        let corr = answered_lens("correctness", render("correctness"), &[]);
        assert!(
            !judged_without(&ctx, &corr, &profiles),
            "inlined rubric must not trigger judged_without"
        );

        // `safety` still names its topic's rubric file, which is not inlined.
        let safety_missing = answered_lens("safety", render("safety"), &[]);
        assert!(
            judged_without(&ctx, &safety_missing, &profiles),
            "an unread topic rubric file must still trigger judged_without"
        );
        let safety_read = answered_lens(
            "safety",
            render("safety"),
            &["/p/skills/rust-review/unsafe.md"],
        );
        assert!(
            !judged_without(&ctx, &safety_read, &profiles),
            "reading the topic rubric file satisfies rubric_read"
        );
    }
}
