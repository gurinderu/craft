use std::path::Path;

use craft_agent::opencode::stream::Denial;

use super::super::tests::host;
use super::super::*;
use crate::run::HostKind;

/// A task of the run `<dir>/run`, laid out as the binary lays it — `tasks/t.md`, its schema
/// `schema` beside it, its answer under `answers/`.
fn task_in(dir: &std::path::Path, schema: &serde_json::Value) -> Task {
    let tasks = dir.join("run").join("tasks");
    std::fs::create_dir_all(&tasks).unwrap();
    std::fs::write(tasks.join("t.schema.json"), schema.to_string()).unwrap();
    Task {
        id: "t".into(),
        label: "lens:t".into(),
        model: "opus".into(),
        prompt_file: tasks.join("t.md"),
        schema_file: tasks.join("t.schema.json"),
        answer_file: dir.join("run").join("answers").join("t.json"),
        agent_type: Some("rust-reviewer".into()),
        consumer_agent: None,
        kind: None,
    }
}

fn refusal(target: &str) -> Denial {
    Denial {
        tool: "read".into(),
        target: target.into(),
        permission: "external_directory".into(),
    }
}

/// A run in `cwd` that gave no answer after the host refused it `targets`; `looked`, another of its
/// tool uses went through.
fn denied_in(targets: &[&str], looked: bool, cwd: &Path) -> AgentError {
    AgentError::Denied {
        denials: targets.iter().map(|t| refusal(t)).collect(),
        looked,
        cwd: cwd.to_path_buf(),
        stderr: "warn: slow".into(),
        stdout: "Out of turns.".into(),
    }
}

/// [`denied_in`] a repository of its own.
fn denied(targets: &[&str], looked: bool) -> AgentError {
    denied_in(targets, looked, Path::new("/work/repo"))
}

/// A schema that lets an answer say it could not look.
fn blockable() -> serde_json::Value {
    serde_json::json!({"type": "object", "properties": {"findings": {"type": "array"}, "blocked": {"type": "object"}}})
}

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

fn reply(denials: &[&str]) -> AgentReply {
    AgentReply {
        structured: Some(serde_json::json!({"findings": []})),
        text: None,
        usage: craft_agent::Usage::default(),
        cost_usd: 0.0,
        denials: denials.iter().map(|&d| d.to_owned()).collect(),
        identity: None,
    }
}

/// An answer given though the host refused some of the run's tool uses stands, and is said
/// degraded — the task named, each refusal once — never read as a clean pass; one given with no
/// refusal is plainly answered (realm @nick/craft, node #857).
#[test]
fn an_answer_despite_refusals_stands_and_is_said_degraded() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let got = outcome_of(
        &task,
        Ok(reply(&["read(/x)", "read(/x)", "bash(cat /y)"])),
        &host(HostKind::OpenCode),
    );
    assert_eq!(
        got,
        Outcome::AnsweredRefused(
            "task lens:t: OpenCode refused it read(/x), bash(cat /y) and it answered anyway — its answer may rest on less than its task asked it to read.".into()
        )
    );
    assert_eq!(got.log_line(), None);
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&task.answer_file).unwrap()).unwrap();
    assert_eq!(written, serde_json::json!({"findings": []}));
    assert_eq!(
        outcome_of(&task, Ok(reply(&[])), &host(HostKind::OpenCode)),
        Outcome::Answered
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

/// What a refused tool use was aimed at is the agent's to write: each is kept to one line of 200
/// characters, and a note lists ten of them and how many more (realm @nick/craft, node #857).
#[test]
fn refused_targets_are_kept_short_and_few() {
    let dir = tempfile::tempdir().unwrap();
    let task = task_in(dir.path(), &blockable());
    let long = format!("/a\n{}", "b".repeat(500));
    let many: Vec<String> = (0..15).map(|i| format!("/r/{i}")).collect();
    let mut targets: Vec<&str> = vec![&long];
    targets.extend(many.iter().map(String::as_str));
    let got = outcome_of(
        &task,
        Err(denied(&targets, false)),
        &host(HostKind::OpenCode),
    );
    let Outcome::Blocked(what) = got else {
        panic!("{got:?}")
    };
    let kept_long = format!("external_directory for /a {}…", "b".repeat(174));
    assert_eq!(kept_long.chars().count(), 201);
    let listed: Vec<String> = std::iter::once(kept_long)
        .chain((0..9).map(|i| format!("external_directory for /r/{i}")))
        .chain(std::iter::once("and 6 more".to_owned()))
        .collect();
    assert_eq!(what, format!("OpenCode denied {}", listed.join("; ")));
    let answered = outcome_of(
        &task,
        Ok(reply(&["read(/x)", &format!("read({long})"), "read(/x)"])),
        &host(HostKind::OpenCode),
    );
    let Outcome::AnsweredRefused(note) = answered else {
        panic!("{answered:?}")
    };
    assert!(
        note.starts_with("task lens:t: OpenCode refused it read(/x), read(/a b"),
        "{note}"
    );
    assert!(note.contains("b… and it answered anyway"), "{note}");
    assert!(!note.contains('\n'), "{note}");
}
