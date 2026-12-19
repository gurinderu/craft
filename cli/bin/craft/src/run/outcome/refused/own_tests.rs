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
        needs_skills: None,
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

/// A file whose name opens with one of the task's is another file; the task's own, named as a word
/// of a command, is its own.
#[test]
fn a_file_named_after_the_tasks_own_is_not_its_own() {
    let home = tempfile::tempdir().unwrap();
    let task = task_under(home.path());
    let own = Own::of(&task);
    let cwd = PathBuf::from("/work/repo");
    let prompt = task.prompt_file.display().to_string();
    let schema = task.schema_file.display().to_string();
    for target in [
        format!("{prompt}.bak"),
        format!("{schema}.tmp"),
        format!("{prompt}.orig/x"),
        format!("cat {prompt}.bak"),
        format!("cat '{prompt} backup'"),
        format!("cat \"{prompt} (copy)\""),
        format!("cat {prompt}\\ backup"),
    ] {
        assert!(!own.named_in(&target, &cwd, None), "{target}");
    }
    for target in [format!("cat {prompt}"), format!("head -1 '{schema}'")] {
        assert!(own.named_in(&target, &cwd, None), "{target}");
    }
}

/// A path with a space in it is one target: it names the task's file whole.
#[test]
fn a_path_with_a_space_names_the_tasks_own_file_whole() {
    let home = tempfile::tempdir().unwrap();
    let task = task_under(&home.path().join("my runs"));
    let own = Own::of(&task);
    let prompt = task.prompt_file.display().to_string();
    assert!(
        own.named_in(&prompt, Path::new("/work/repo"), None),
        "{prompt}"
    );
}

/// A command names the task's file by a quoted path with a space in it, as a shell reads it: in
/// single quotes, in double quotes, or with a quote escaped in it; a file named after it, quoted
/// alike, is another file.
#[test]
fn a_quoted_path_with_a_space_in_a_command_names_the_tasks_own_file() {
    let home = tempfile::tempdir().unwrap();
    let task = task_under(&home.path().join("it's my runs"));
    let own = Own::of(&task);
    let cwd = PathBuf::from("/work/repo");
    let prompt = task.prompt_file.display().to_string();
    let schema = task.schema_file.display().to_string();
    let single = |p: &str| format!("'{}'", p.replace('\'', r"'\''"));
    let double = |p: &str| format!("\"{}\"", p.replace('"', "\\\""));
    for target in [
        format!("cat {}", single(&prompt)),
        format!("head -1 {}", double(&prompt)),
        format!("wc -l {} | sort", double(&schema)),
        format!("cat {}", prompt.replace(' ', r"\ ").replace('\'', r"\'")),
    ] {
        assert!(own.named_in(&target, &cwd, None), "{target}");
    }
    for target in [
        format!("cat {}", single(&format!("{prompt}.bak"))),
        format!("cat {}", double(&format!("{prompt}.bak"))),
        format!("cat {} x", single(&schema).replace(".json", ".json.tmp")),
    ] {
        assert!(!own.named_in(&target, &cwd, None), "{target}");
    }
}

/// A command the target runs inside it — substituted, or a shell's `-c` string — names the task's
/// file by a quoted path with a space in it.
#[test]
fn a_command_inside_the_target_names_the_tasks_own_file() {
    let home = tempfile::tempdir().unwrap();
    let task = task_under(&home.path().join("my runs"));
    let own = Own::of(&task);
    let prompt = task.prompt_file.display().to_string();
    let cwd = PathBuf::from("/work/repo");
    assert!(own.named_in(&format!("x=\"$(cat '{prompt}')\""), &cwd, None));
    assert!(own.named_in(&format!("bash -c \"cat '{prompt}'\""), &cwd, None));
    assert!(!own.named_in(&format!("bash -c \"cat '{prompt}.bak'\""), &cwd, None));
}
