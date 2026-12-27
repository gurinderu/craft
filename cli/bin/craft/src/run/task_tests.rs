use std::path::Path;

use serde_json::json;

use super::*;

fn task(agent: Option<&str>, consumer: Option<&str>) -> Task {
    Task {
        id: "t1".into(),
        label: "t1".into(),
        model: "opus".into(),
        prompt_file: "/run/tasks/t1.md".into(),
        schema_file: "/run/tasks/t1.schema.json".into(),
        answer_file: "/run/answers/t1.json".into(),
        agent_type: agent.map(str::to_owned),
        consumer_agent: consumer.map(str::to_owned),
        kind: None,
        needs_skills: None,
    }
}

#[test]
fn a_step_task_is_read_and_a_malformed_one_refused() {
    let step = json!({"tasks": [
        {"id": "a", "label": "A", "model": "haiku", "promptFile": "/p", "schemaFile": "/s", "answerFile": "/a", "kind": "lens"},
        {"id": "b", "label": "B", "model": "opus", "promptFile": "/p2", "schemaFile": "/s2", "answerFile": "/a2", "kind": "lens", "needsSkills": false},
        {"id": "c", "label": "C", "model": "opus", "promptFile": "/p3", "schemaFile": "/s3", "answerFile": "/a3", "kind": "lens", "needsSkills": true}
    ]});
    let tasks = tasks_of(&step).unwrap();
    assert_eq!(tasks[0].kind.as_deref(), Some("lens"));
    assert_eq!(tasks[0].agent_type, None);
    assert_eq!(tasks[0].needs_skills, None);
    assert_eq!(tasks[1].needs_skills, Some(false));
    assert_eq!(tasks[2].needs_skills, Some(true));
    let relative = json!({"tasks": [{"id": "a", "label": "A", "model": "haiku", "promptFile": "p", "schemaFile": "/s", "answerFile": "/a"}]});
    tasks_of(&relative).unwrap_err();
    tasks_of(&json!({"tasks": []})).unwrap_err();
}

#[test]
fn the_rubric_is_crafts_agent_or_the_consumers_its_frontmatter_cut() {
    let root = tempfile::tempdir().unwrap();
    let repo = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("agents")).unwrap();
    std::fs::write(
        root.path().join("agents/rust-reviewer.md"),
        "---\nname: rust-reviewer\n---\n\nReview Rust.\n",
    )
    .unwrap();
    std::fs::create_dir_all(repo.path().join(".claude/agents")).unwrap();
    std::fs::write(repo.path().join(".claude/agents/mine.md"), "Mine.").unwrap();
    let (r, p) = (root.path(), repo.path());
    let got = rubric_of(&task(Some("rust-reviewer"), None), r, p);
    assert_eq!(got.body, "Review Rust.");
    assert_eq!(got.missing(), "");
    assert_eq!(rubric_of(&task(None, Some("mine")), r, p).body, "Mine.");
    let gone = rubric_of(&task(Some("nix-reviewer"), None), r, p);
    assert_eq!(gone.missing(), "nix-reviewer");
    assert_eq!(rubric_of(&task(Some("../x"), None), r, p).body, "");
    assert_eq!(rubric_of(&task(None, None), r, p), Rubric::default());
}

#[test]
fn the_root_is_written_in_and_the_skills_are_named_as_files() {
    let root = Path::new("/plugin");
    assert_eq!(
        spell_root("read ${CLAUDE_PLUGIN_ROOT}/skills/x", root),
        "read /plugin/skills/x"
    );
    assert!(skill_line(root).contains("/plugin/skills/<name>/SKILL.md"));
    assert_eq!(headed("", "task"), "task");
    assert!(headed("body", "task").starts_with("body\n\n---\n\nThe task below is your whole task"));
}

/// In a clone without symlinks a skill is named where its file is, not under the text file that
/// stands for the delivery's link.
#[test]
fn a_skill_of_a_clone_without_symlinks_is_named_where_it_is() {
    let d = tempfile::tempdir().unwrap();
    let root = super::super::linkless::linkless(d.path(), true);
    let skills = d.path().join("skills").display().to_string();
    assert_eq!(
        spell_root(
            "read ${CLAUDE_PLUGIN_ROOT}/skills/x, ${CLAUDE_PLUGIN_ROOT}",
            &root
        ),
        format!("read {skills}/x, {}", root.display())
    );
    assert!(skill_line(&root).contains(&format!("{skills}/<name>/SKILL.md")));
}
