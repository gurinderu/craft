use std::path::{Path, PathBuf};

use super::*;

/// A task whose files lie under `<home>/run/tasks/`, its prompt written.
fn task_under(home: &Path) -> Task {
    let tasks = home.join("run").join("tasks");
    std::fs::create_dir_all(&tasks).unwrap();
    std::fs::write(tasks.join("t.md"), "the brief").unwrap();
    Task {
        id: "t".into(),
        label: "t".into(),
        model: "opus".into(),
        prompt_file: tasks.join("t.md"),
        schema_file: tasks.join("t.schema.json"),
        answer_file: home.join("run").join("answers").join("t.json"),
        agent_type: None,
        consumer_agent: None,
        kind: None,
    }
}

/// A path under `~` is under the home directory, the file named by it the task's own; with no home
/// known, `~` is a name like another.
#[test]
fn a_target_from_the_home_directory_names_the_tasks_own_file() {
    let home = tempfile::tempdir().unwrap();
    let task = task_under(home.path());
    let own = Own::of(&task);
    let cwd = PathBuf::from("/work/repo");
    for target in [
        "~/run/tasks/t.md",
        "~/run/tasks/t.schema.json",
        "~/run/tasks/t.pi.md",
        "head -1 \"~/run/tasks/t.md\"",
        "--file=~/run/tasks/t.md",
    ] {
        assert!(own.named_in(target, &cwd, Some(home.path())), "{target}");
        assert!(!own.named_in(target, &cwd, None), "{target}: no home");
    }
    // `~run/…` is the home of a user named `run`, not this one's.
    for target in ["~", "~/run", "~/run/tasks/t", "~run/tasks/t.md", ""] {
        assert!(!own.named_in(target, &cwd, Some(home.path())), "{target}");
    }
}

/// A relative target is read from where the tool use ran.
#[test]
fn a_relative_target_is_read_from_the_tool_uses_directory() {
    let home = tempfile::tempdir().unwrap();
    let task = task_under(home.path());
    let own = Own::of(&task);
    let repo = home.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    assert!(own.named_in("../run/tasks/t.md", &repo, None));
    assert!(own.named_in("cat ../run/tasks/t.md | head", &repo, None));
    assert!(own.named_in("(../run/tasks/t.pi.md)", &repo, None));
    assert!(!own.named_in("../run/tasks/t.md", &home.path().join("run/tasks"), None));
    assert!(!own.named_in("t.md", &repo, None));
}
