//! A run with no answer whose refusals were incidental: left unanswered, to be asked again (realm
//! @nick/craft, node #857).

use super::super::super::tests::host;
use super::*;
use crate::run::HostKind;

/// A refusal of nothing the task needs, beside a look that went through, is incidental to why the
/// run gave no answer: it is handed out again, as one that gave none is, the refusal named (realm
/// @nick/craft, node #857).
#[test]
fn an_incidental_refusal_with_no_answer_is_unanswered_and_named_to_be_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    // Beside the run's folder, not in it: a sibling whose name it opens.
    let sibling = format!("{}-2/tasks/t.md", dir.path().join("run").display());
    let got = outcome_of(
        &task,
        Err(denied(
            &["/home/u/.cargo/registry/src/x.rs", &sibling],
            true,
        )),
        &host(HostKind::OpenCode),
    );
    assert_eq!(
        got,
        Outcome::Unanswered {
            why: format!(
                "OpenCode gave no answer: warn: slow Out of turns.; it also refused external_directory for /home/u/.cargo/registry/src/x.rs; external_directory for {sibling}, none of them the task's own files"
            ),
            said: Some("warn: slow".into()),
            wrote: Some("warn: slow".into()),
        }
    );
    assert!(!task.answer_file.exists(), "nothing is written for it");
}

/// A refusal of another file in the run's folder — the consumers list a lens is pointed at as extra
/// context, or the folder itself — is incidental: the task's brief and schema reach its agent
/// without the folder, so asked again it may answer (realm @nick/craft, node #857).
#[test]
fn a_refusal_of_another_file_in_the_run_folder_is_unanswered_to_be_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let run = dir.path().join("run");
    let consumers = run.join("consumers.json").display().to_string();
    let run_itself = run.display().to_string();
    for target in [&consumers, &run_itself] {
        let got = outcome_of(
            &task,
            Err(denied(&[target], true)),
            &host(HostKind::OpenCode),
        );
        assert_eq!(
            got,
            Outcome::Unanswered {
                why: format!(
                    "OpenCode gave no answer: warn: slow Out of turns.; it also refused external_directory for {target}, none of them the task's own files"
                ),
                said: Some("warn: slow".into()),
                wrote: Some("warn: slow".into()),
            },
            "{target}"
        );
        assert!(!task.answer_file.exists(), "{target}: nothing is written");
    }
}

/// A task whose schema cannot say it could not look is left unanswered, as one that gave no
/// answer is, the refusal its words; no answer is written for the binary to refuse.
#[test]
fn a_denied_run_whose_schema_cannot_say_so_is_unanswered_with_the_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(
        dir.path(),
        &serde_json::json!({"type": "object", "properties": {"verdict": {"type": "string"}}}),
    );
    let what = "OpenCode denied external_directory for /elsewhere";
    let refused = Outcome::Unanswered {
        why: format!("{what} and gave no answer"),
        said: Some(what.into()),
        wrote: Some(what.into()),
    };
    assert_eq!(
        outcome_of(
            &task,
            Err(denied(&["/elsewhere"], false)),
            &host(HostKind::OpenCode)
        ),
        refused
    );
    assert!(!task.answer_file.exists());
    std::fs::write(&task.schema_file, "not json").unwrap();
    assert_eq!(
        outcome_of(
            &task,
            Err(denied(&["/elsewhere"], false)),
            &host(HostKind::OpenCode)
        ),
        refused,
        "a schema that is not JSON cannot say it either"
    );
    assert!(!task.answer_file.exists());
}

/// opencode writes nothing on stderr: a task left unanswered over an incidental refusal is said to
/// have died of the refusal, so a round that died whole still names it (realm @nick/craft, nodes
/// #666, #857).
#[test]
fn an_incidental_refusal_with_nothing_on_stderr_is_the_words_it_died_with() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let got = outcome_of(
        &task,
        Err(AgentError::Denied {
            denials: vec![refusal("/x"), refusal("/x")],
            looked: true,
            cwd: dir.path().to_path_buf(),
            stderr: String::new(),
            stdout: "Out of turns.".into(),
            spent: Box::default(),
        }),
        &host(HostKind::OpenCode),
    );
    let Outcome::Unanswered { said, wrote, .. } = got else {
        panic!("{got:?}")
    };
    let words = "OpenCode refused external_directory for /x";
    assert_eq!(said.as_deref(), Some(words));
    assert_eq!(wrote.as_deref(), Some(words));
}
