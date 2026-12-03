//! A run with no answer that could not look: nothing went through, or a refusal hit the task's own
//! files however spelled (realm @nick/craft, node #857).

use super::super::tests::host;
use super::super::*;
use super::support::*;
use crate::run::HostKind;

/// A run with no answer none of whose tool uses went through could not look: asked again it meets
/// the same refusal, so its answer says so in the host's words and the binary fails it (realm
/// @nick/craft, nodes #511, #857).
#[test]
fn a_run_whose_every_tool_use_was_refused_could_not_look_in_the_hosts_words() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let what = "OpenCode denied external_directory for /elsewhere; external_directory for /other";
    assert_eq!(
        outcome_of(
            &task,
            Err(denied(&["/elsewhere", "/other", "/elsewhere"], false)),
            &host(HostKind::OpenCode)
        ),
        Outcome::Blocked(what.into())
    );
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&task.answer_file).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({"blocked": {"couldNotLook": true, "what": what}})
    );
}

/// A refusal aimed at the task's own files — its prompt or its schema — kept it from looking,
/// whatever else of it went through (realm @nick/craft, node #857).
#[test]
fn a_refusal_of_the_tasks_own_files_could_not_look_though_another_tool_use_went_through() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let prompt = task.prompt_file.display().to_string();
    let schema = task.schema_file.display().to_string();
    let command = format!("cat {prompt}");
    for target in [&prompt, &schema, &command] {
        let got = outcome_of(
            &task,
            Err(denied(&["/elsewhere", target], true)),
            &host(HostKind::OpenCode),
        );
        assert!(
            matches!(&got, Outcome::Blocked(what) if what.contains(target.as_str())),
            "{target}: {got:?}"
        );
    }
}

/// A refusal of the task's prompt file alone, beside a look that went through, could not look: its
/// answer says so in the host's words and the binary fails it, not handing it out again (realm
/// @nick/craft, node #857).
#[test]
fn a_refusal_of_the_prompt_file_could_not_look_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let prompt = task.prompt_file.display().to_string();
    let what = format!("OpenCode denied external_directory for {prompt}");
    assert_eq!(
        outcome_of(
            &task,
            Err(denied(&[&prompt], true)),
            &host(HostKind::OpenCode)
        ),
        Outcome::Blocked(what.clone())
    );
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&task.answer_file).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({"blocked": {"couldNotLook": true, "what": what}})
    );
}

/// A task not on craft's own agent is pointed at a copy of its prompt with the plugin root written
/// in: a refusal of that copy is a refusal of its prompt, and it could not look (realm
/// @nick/craft, node #857).
#[test]
fn a_refusal_of_the_prompt_copy_the_task_was_pointed_at_could_not_look() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let copy = crate::run::host::prompt_copy(&task.prompt_file);
    let copy = copy.display().to_string();
    assert_eq!(
        outcome_of(
            &task,
            Err(denied(&["/elsewhere", &copy], true)),
            &host(HostKind::OpenCode)
        ),
        Outcome::Blocked(format!(
            "OpenCode denied external_directory for /elsewhere; external_directory for {copy}"
        ))
    );
}

/// The task's own files spelled relative to where the run's tool uses ran, or through a symlink,
/// are its own files still; the run's folder and another file in it are not (realm @nick/craft,
/// node #857).
#[test]
fn a_refusal_of_the_tasks_own_files_spelled_another_way_could_not_look() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    std::fs::write(&task.prompt_file, "the brief").unwrap();
    let repo = dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    #[cfg(unix)]
    std::os::unix::fs::symlink(dir.path().join("run"), dir.path().join("link")).unwrap();
    let linked = dir.path().join("link/tasks/t.md").display().to_string();
    let mut own = vec![
        "../run/tasks/t.md",
        "cat '../run/tasks/t.md'",
        "./../run/tasks/./t.schema.json",
        "../run/tasks/t.pi.md",
    ];
    if cfg!(unix) {
        own.push(&linked);
    }
    for target in own {
        let got = outcome_of(
            &task,
            Err(denied_in(&[target], true, &repo)),
            &host(HostKind::OpenCode),
        );
        assert!(matches!(&got, Outcome::Blocked(_)), "{target}: {got:?}");
        std::fs::remove_file(&task.answer_file).unwrap();
    }
    for target in ["../run", "../run/consumers.json", "../run/tasks"] {
        let got = outcome_of(
            &task,
            Err(denied_in(&[target], true, &repo)),
            &host(HostKind::OpenCode),
        );
        assert!(
            matches!(&got, Outcome::Unanswered { .. }),
            "{target}: {got:?}"
        );
    }
}
