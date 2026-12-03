use std::path::PathBuf;

use craft_agent::opencode::stream::Denial;

use super::*;
use crate::run::HostKind;
use crate::run::models::thinking_table;

fn host(kind: HostKind) -> Host {
    Host {
        kind,
        models: std::iter::empty().collect(),
        thinking: thinking_table("", "--thinking").unwrap(),
        command: PathBuf::from("x"),
        agents: None,
        archived: true,
        delegate: None,
    }
}

fn wrote(e: AgentError) -> Option<String> {
    let o = quit_or(HostKind::OpenCode, e);
    let Outcome::Unanswered { wrote, .. } = o else {
        panic!("{o:?}")
    };
    wrote
}

fn quit_or(kind: HostKind, e: AgentError) -> Outcome {
    let task = Task {
        id: "t".into(),
        label: "t".into(),
        model: "opus".into(),
        prompt_file: PathBuf::from("/p"),
        schema_file: PathBuf::from("/s"),
        answer_file: PathBuf::from("/a"),
        agent_type: None,
        consumer_agent: None,
        kind: None,
    };
    outcome_of(&task, Err(e), &host(kind))
}

fn quit(stderr: &str, stdout: &str, errors: &[&str]) -> AgentError {
    AgentError::Quit {
        code: Some(1),
        stderr: stderr.into(),
        stdout: stdout.into(),
        errors: errors.iter().map(|&e| e.to_owned()).collect(),
    }
}

fn failed(subtype: &str) -> Option<String> {
    wrote(AgentError::Failed {
        subtype: subtype.into(),
    })
}

/// A failed exit's words are its last error event's, as the backend read them, else stderr's:
/// never its stdout, an event stream or a reply (realm @nick/craft, node #666).
#[test]
fn a_failed_exit_wrote_its_error_not_its_stream_or_reply() {
    let events = "{\"type\":\"step_start\"}";
    assert_eq!(
        wrote(quit(
            "loading plugins",
            "Insufficient Balance",
            &["Insufficient Balance"]
        ))
        .as_deref(),
        Some("Insufficient Balance")
    );
    // A provider's raw error body opens as an event does, and is still the error.
    let body = "{\"type\":\"error\",\"error\":{\"message\":\"overloaded\"}}";
    assert_eq!(
        wrote(quit("loading plugins", body, &[body])).as_deref(),
        Some(body)
    );
    assert_eq!(
        wrote(quit("", "x", &["first", "APIError:\n  upstream refused"])).as_deref(),
        Some("APIError: upstream refused")
    );
    assert_eq!(
        wrote(quit("killed: out of memory", events, &[])).as_deref(),
        Some("killed: out of memory")
    );
    assert_eq!(wrote(quit("", events, &[])), None);
    assert_eq!(
        wrote(quit("rate limited", "Here is my review.", &[])).as_deref(),
        Some("rate limited")
    );
    assert_eq!(wrote(quit("", "Here is my review.", &[])), None);
    let long = "e".repeat(400);
    assert_eq!(
        wrote(quit("", "", &[&long])).map(|l| l.chars().count()),
        Some(300)
    );
}

/// A clean exit with no answer is read by stderr alone, a failed one by its stderr; craft's own
/// errors say nothing (realm @nick/craft, node #666).
#[test]
fn a_dead_agent_wrote_only_its_own_words() {
    let no_answer = |stderr: &str| AgentError::NoAnswer {
        stderr: stderr.into(),
        stdout: "Here is my review in prose.".into(),
    };
    assert_eq!(wrote(no_answer("")), None);
    assert_eq!(
        wrote(no_answer("overloaded")).as_deref(),
        Some("overloaded")
    );
    assert_eq!(
        wrote(AgentError::Exit {
            code: Some(2),
            stderr: "segfault".into()
        })
        .as_deref(),
        Some("segfault")
    );
    assert_eq!(wrote(AgentError::NotAnObject), None);
}

/// A delegated task's failure is the runtime's error, the retry's when the plugin tried once more
/// alone; the plugin's and the binary's own words are none of the agent's (realm @nick/craft, node
/// #666).
#[test]
fn a_delegated_failure_is_read_by_the_runtime_error_alone() {
    assert_eq!(
        failed("the child session failed (provider.no-route): no route").as_deref(),
        Some("provider.no-route: no route")
    );
    assert_eq!(
        failed("the child session failed (provider.no-route)").as_deref(),
        Some("provider.no-route")
    );
    assert_eq!(
        failed("the child session failed (unknown): Insufficient Balance").as_deref(),
        Some("Insufficient Balance")
    );
    assert_eq!(
        failed("the child session failed (api.error): upstream refused\n  retry later").as_deref(),
        Some("api.error: upstream refused retry later")
    );
    assert_eq!(
        failed(
            "the child session was stopped at its deadline (tried once more alone: the child session failed (provider.no-route): no route)"
        )
        .as_deref(),
        Some("provider.no-route: no route")
    );
    let retried = |second: &str| failed(&format!("broke (tried once more alone: {second})"));
    assert_eq!(
        retried("the child session failed (x)").as_deref(),
        Some("x")
    );
    assert_eq!(
        retried("the child session failed (x): bad (400)").as_deref(),
        Some("x: bad (400)")
    );
    // The plugin's and the binary's own words are none of the agent's.
    for own in [
        "the child session failed (outcome interrupted): the agent loop ended without succeeding",
        "the child session failed (unknown)",
        "the child session was stopped at its deadline",
        "its reply could not be read: it is not UTF-8",
    ] {
        assert_eq!(failed(own), None, "{own}");
    }
}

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

/// A run that gave no answer after the host refused it `targets`; `looked`, another of its tool
/// uses went through.
fn denied(targets: &[&str], looked: bool) -> AgentError {
    AgentError::Denied {
        denials: targets.iter().map(|t| refusal(t)).collect(),
        looked,
        cwd: PathBuf::from("/work/repo"),
        stderr: "warn: slow".into(),
        stdout: "Out of turns.".into(),
    }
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
