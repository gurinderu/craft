use craft_review::prompts::PromptContext;
use craft_step::{Kind, Model};
use serde_json::json;

use super::{bind, block, required};
use crate::kind::AuditKind;
use crate::state::Task;
use linkless::linkless;

#[path = "../../../../../test-support/linkless.rs"]
mod linkless;

fn installation() -> (tempfile::TempDir, PromptContext) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for skill in ["review-rules", "rust-testing"] {
        std::fs::create_dir_all(root.join("skills").join(skill)).unwrap();
        std::fs::write(root.join(format!("skills/{skill}/SKILL.md")), "a rubric").unwrap();
    }
    for rule in ["severity", "classes", "sweeps"] {
        std::fs::write(
            root.join(format!("skills/review-rules/{rule}.md")),
            "a rule",
        )
        .unwrap();
    }
    let ctx = PromptContext {
        craft_root: Some(root.display().to_string()),
        installed_only: true,
        ..PromptContext::default()
    };
    (dir, ctx)
}

#[test]
fn related_rules_are_required_recursively_and_missing_files_are_not_ignored() {
    let (d, ctx) = installation();
    let at = d.path().join("skills/rust-testing");
    std::fs::write(at.join("SKILL.md"), "Read [rules](rules.md#details).").unwrap();
    std::fs::write(at.join("rules.md"), "Read [nested](nested.md).").unwrap();
    let r = required(&ctx, &[], "Load the rust-testing skill.");
    assert_eq!(
        r.rubric_missing,
        [at.join("nested.md").display().to_string()]
    );
    assert!(
        r.rubric_files
            .contains(&at.join("rules.md").display().to_string())
    );
    std::fs::remove_file(at.join("SKILL.md")).unwrap();
    let r = required(&ctx, &[], "Load the rust-testing skill.");
    assert_eq!(
        r.rubric_missing,
        [at.join("SKILL.md").display().to_string()]
    );
    let b = block(&required(&ctx, &[], "Load the rust-testing skill."));
    assert!(b.contains("INCOMPLETE"), "{b}");
    assert!(!b.contains("CLAUDE_PLUGIN_ROOT"), "{b}");
}

#[test]
fn the_block_every_kind_gets_leaves_the_gate_alone() {
    let (d, plain) = installation();
    let (gated_dir, _) = installation();
    let root = gated_dir.path().join("gate");
    std::fs::create_dir(&root).unwrap();
    std::fs::rename(gated_dir.path().join("skills"), root.join("skills")).unwrap();
    let at = |craft_root: Option<String>| PromptContext {
        craft_root,
        ..plain.clone()
    };
    let gated = at(Some(root.display().to_string()));
    std::fs::remove_file(d.path().join("skills/rust-testing/SKILL.md")).unwrap();
    // One with a file it lacks, one under a directory named `gate`, one with no root to name.
    for ctx in [&plain, &gated, &at(None)] {
        let r = required(ctx, &[], "Load the rust-testing skill.");
        // The block's own words: a path it gives may hold anything, `gate` too.
        let mut words = block(&r);
        for path in r.rubric_files.iter().chain(&r.rubric_missing) {
            if std::path::Path::new(path).is_absolute() {
                words = words.replace(path, "");
            }
        }
        assert!(
            words.contains("SKILL FILES")
                && !words.contains("gate")
                && !words.contains("RUBRIC SCOPE"),
            "{words}"
        );
    }
}

#[test]
fn every_kind_requires_all_installed_paths_even_without_a_named_agent() {
    let (_d, ctx) = installation();
    for kind in [
        AuditKind::Lens {
            profile: "rust".into(),
            lens: "tests".into(),
            batch: 0,
        },
        AuditKind::Dimension {
            name: "rust-tests-cov".into(),
        },
        AuditKind::Verify {
            profile: "rust".into(),
            findings: vec![0],
        },
    ] {
        let mut t = Task::new(
            "t".into(),
            "t".into(),
            "Load the rust-testing skill.".into(),
            Model::Opus,
            crate::prompts::lens_schema().unwrap(),
            kind,
        );
        bind(&ctx, &mut t, "");
        assert!(t.agent_type.is_none());
        assert!(t.marks.rubric_missing.is_empty());
        assert_eq!(t.marks.rubric_files.len(), 5);
        let a = json!({"rubricRead": t.marks.rubric_files});
        assert_eq!(AuditKind::blocked(&t, &a), None);
        for index in 0..t.marks.rubric_files.len() {
            let mut partial = a.clone();
            partial["rubricRead"].as_array_mut().unwrap().remove(index);
            assert!(
                AuditKind::blocked(&t, &partial)
                    .unwrap()
                    .contains("not read")
            );
        }
        t.marks.rubric_missing.push("missing required rule".into());
        assert!(AuditKind::blocked(&t, &a).unwrap().contains("unavailable"));
    }
}

#[test]
fn dispatched_requirements_stay_the_same_in_the_prompt_and_answer_check() {
    let (d, ctx) = installation();
    let mut task = Task::new(
        "t".into(),
        "t".into(),
        "Load the rust-testing skill.".into(),
        Model::Opus,
        crate::prompts::lens_schema().unwrap(),
        AuditKind::Dimension {
            name: "test-health".into(),
        },
    );
    bind(&ctx, &mut task, "");
    let before = crate::prompts::written(&ctx, &task).unwrap();
    std::fs::write(
        d.path().join("skills/rust-testing/SKILL.md"),
        "[new](new.md)",
    )
    .unwrap();
    assert_eq!(crate::prompts::written(&ctx, &task).unwrap(), before);
    assert_eq!(
        AuditKind::blocked(&task, &json!({"rubricRead": task.marks.rubric_files})),
        None
    );
}

#[test]
fn related_links_cannot_read_outside_the_installed_skills() {
    let (d, ctx) = installation();
    let outside = d.path().join("skills-sibling/project.md");
    std::fs::create_dir_all(outside.parent().unwrap()).unwrap();
    std::fs::write(&outside, "project criteria").unwrap();
    for target in [
        "../../skills-sibling/project.md".to_owned(),
        outside.display().to_string(),
    ] {
        std::fs::write(
            d.path().join("skills/rust-testing/SKILL.md"),
            format!("[rule]({target})"),
        )
        .unwrap();
        let r = required(&ctx, &[], "Load the rust-testing skill.");
        assert_eq!(r.rubric_missing.len(), 1, "{r:?}");
        assert!(r.rubric_missing[0].contains("outside installed skills"));
        assert!(!r.rubric_files.contains(&outside.display().to_string()));
    }
}

#[test]
#[cfg(unix)]
fn a_regular_rule_that_cannot_be_read_is_unavailable_beside_readable_rules() {
    use std::os::unix::fs::PermissionsExt;
    let (d, ctx) = installation();
    let at = d.path().join("skills/rust-testing/SKILL.md");
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o000)).unwrap();
    assert!(at.is_file());
    if std::fs::read_to_string(&at).is_ok() {
        use std::io::Write;
        writeln!(
            std::io::stderr(),
            "permission-denial probe skipped: this account can read mode 000 files"
        )
        .unwrap();
        return;
    }
    let r = required(&ctx, &[], "Load the rust-testing skill.");
    assert_eq!(r.rubric_missing, [at.display().to_string()]);
    assert_eq!(r.rubric_files.len(), 4);
    assert!(
        r.rubric_files.contains(
            &d.path()
                .join("skills/review-rules/SKILL.md")
                .display()
                .to_string()
        )
    );
}

#[test]
fn external_links_and_non_markdown_assets_are_not_required_rule_files() {
    let (d, ctx) = installation();
    std::fs::write(
        d.path().join("skills/rust-testing/SKILL.md"),
        "[web](https://example.org/rules.md) [image](diagram.png) [here](#section)",
    )
    .unwrap();
    let r = required(&ctx, &[], "Load the rust-testing skill.");
    assert!(r.rubric_missing.is_empty(), "{r:?}");
    assert_eq!(r.rubric_files.len(), 5);
}

#[test]
fn a_blank_required_rule_is_unavailable() {
    let (d, ctx) = installation();
    let at = d.path().join("skills/review-rules/severity.md");
    std::fs::write(&at, " \n\t").unwrap();
    let r = required(&ctx, &[], "Load the rust-testing skill.");
    assert_eq!(r.rubric_missing, [at.display().to_string()]);
    assert!(!r.rubric_files.contains(&at.display().to_string()));
}

#[test]
#[cfg(unix)]
fn a_fifo_rule_is_unavailable_without_blocking_other_rubrics() {
    let (d, ctx) = installation();
    let at = d.path().join("skills/rust-testing/SKILL.md");
    std::fs::remove_file(&at).unwrap();
    assert!(
        std::process::Command::new("mkfifo")
            .arg(&at)
            .status()
            .unwrap()
            .success()
    );
    let (send, recv) = std::sync::mpsc::channel();
    let worker = std::thread::spawn(move || {
        let result = required(&ctx, &[], "Load the rust-testing skill.");
        send.send(result).unwrap();
    });
    let r = recv
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("rubric preflight blocked on a FIFO");
    worker.join().unwrap();
    assert_eq!(r.rubric_missing, [at.display().to_string()]);
    assert_eq!(r.rubric_files.len(), 4);
}

#[test]
#[cfg(unix)]
fn a_related_rule_symlink_cannot_replace_installed_criteria() {
    let (d, ctx) = installation();
    let outside = d.path().join("project.md");
    std::fs::write(&outside, "project criteria").unwrap();
    let skill = d.path().join("skills/rust-testing");
    std::os::unix::fs::symlink(&outside, skill.join("linked.md")).unwrap();
    std::fs::write(skill.join("SKILL.md"), "[rule](linked.md)").unwrap();
    let r = required(&ctx, &[], "Load the rust-testing skill.");
    assert_eq!(r.rubric_missing.len(), 1, "{r:?}");
    assert!(r.rubric_missing[0].contains("outside installed skills"));
    assert!(!r.rubric_files.contains(&outside.display().to_string()));
}

#[test]
fn a_word_naming_no_installed_skill_is_no_required_rubric() {
    let (d, ctx) = installation();
    let prompt =
        "Finding: the owning skill decides, as the rust skill says. Load the rust-testing skill.";
    let r = required(&ctx, &[], prompt);
    assert!(r.rubric_missing.is_empty(), "{r:?}");
    assert_eq!(r.rubric_files.len(), 5, "{r:?}");
    // A skill the installation holds whose rubric is gone stays required, and missing.
    std::fs::remove_file(d.path().join("skills/rust-testing/SKILL.md")).unwrap();
    let r = required(&ctx, &[], prompt);
    assert_eq!(
        r.rubric_missing,
        [d.path()
            .join("skills/rust-testing/SKILL.md")
            .display()
            .to_string()]
    );
}

#[test]
fn a_skill_the_template_names_stays_required_where_the_installation_lacks_it_and_prose_does_not() {
    let (d, ctx) = installation();
    let absent = d.path().join("skills/rust-navigation/SKILL.md");
    let own = vec!["rust-navigation".to_owned()];
    let prompt = "Load the rust-navigation skill. Finding: the owning skill decides.";
    let r = required(&ctx, &own, prompt);
    assert_eq!(r.rubric_missing, [absent.display().to_string()], "{r:?}");
    assert_eq!(r.rubric_skills, own);
    let r = required(&ctx, &[], prompt);
    assert!(r.rubric_missing.is_empty(), "{r:?}");
}

#[test]
fn a_rubric_file_the_template_names_is_required_by_its_own_path_with_what_it_links() {
    let (d, ctx) = installation();
    let at = d.path().join("skills/rust-review");
    std::fs::create_dir_all(&at).unwrap();
    let own = vec!["rust-review/unsafe.md".to_owned()];
    let prompt = "Load the rust-review/unsafe.md rubric.";
    let shown = |name: &str| at.join(name).display().to_string();
    let r = required(&ctx, &own, prompt);
    assert_eq!(r.rubric_missing, [shown("unsafe.md")], "{r:?}");
    std::fs::write(at.join("unsafe.md"), "[ffi](traits.md)").unwrap();
    std::fs::write(at.join("traits.md"), "traits").unwrap();
    std::fs::write(at.join("SKILL.md"), "the whole skill, which nobody named").unwrap();
    let r = required(&ctx, &own, prompt);
    assert!(r.rubric_missing.is_empty(), "{r:?}");
    for (name, read) in [
        ("unsafe.md", true),
        ("traits.md", true),
        ("SKILL.md", false),
    ] {
        assert_eq!(r.rubric_files.contains(&shown(name)), read, "{name}: {r:?}");
    }
}

#[test]
fn a_task_bound_without_an_installation_keeps_its_templates_skills_for_a_later_rebind() {
    let (d, ctx) = installation();
    let mut t = Task::new(
        "t".into(),
        "t".into(),
        "Load the rust-navigation skill.".into(),
        Model::Opus,
        crate::prompts::lens_schema().unwrap(),
        AuditKind::Dimension {
            name: "rust-tests-cov".into(),
        },
    );
    bind(
        &PromptContext::default(),
        &mut t,
        "Load the rust-navigation skill.",
    );
    super::rebind(&ctx, &mut t);
    let absent = d.path().join("skills/rust-navigation/SKILL.md");
    assert_eq!(t.marks.rubric_missing, [absent.display().to_string()]);
}

/// A root whose `skills` link a clone without symlinks left as a text file: its rubrics are the
/// real files, none refused as outside the installation.
#[test]
fn a_clone_without_symlinks_binds_the_real_rubrics() {
    let d = tempfile::tempdir().unwrap();
    let ctx = PromptContext {
        craft_root: Some(linkless(d.path(), true).display().to_string()),
        installed_only: true,
        ..PromptContext::default()
    };
    let r = required(&ctx, &[], "Load the review-rules skill.");
    assert!(r.rubric_missing.is_empty(), "{r:?}");
    let rules = d.path().canonicalize().unwrap().join("skills/review-rules");
    let files = ["SKILL.md", "classes.md", "severity.md", "sweeps.md"];
    assert_eq!(
        r.rubric_files,
        files.map(|f| rules.join(f).display().to_string())
    );
}
