//! The loop on the opencode host, against the stand-in `opencode` of [`super`]: the agent each
//! task runs as, the degraded note when `rust-reviewer` is missing, and the events of the run.

use serde_json::json;

use super::*;

/// Each call's argv, sorted.
fn argvs(bench: &Bench) -> Vec<String> {
    let mut argvs: Vec<String> = std::fs::read_dir(bench.path("log"))
        .unwrap()
        .filter_map(|e| {
            let e = e.unwrap();
            e.file_name()
                .to_string_lossy()
                .starts_with("argv-")
                .then(|| std::fs::read_to_string(e.path()).unwrap().trim().to_owned())
        })
        .collect();
    argvs.sort();
    argvs
}

#[tokio::test]
async fn an_own_task_runs_on_its_agent_bare_and_every_other_on_review_task_with_its_body() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into(), "rust-reviewer".into()]);
    let fake = bench.fake(vec![
        Spec("a", "do a", Some("rust-reviewer")),
        Spec("b", "do b", None),
    ]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(bench.answer("a"), json!({"answer": "ok"}));
    assert_eq!(
        argvs(&bench),
        [
            "run --format json --agent review-task --model big",
            "run --format json --agent rust-reviewer --model big"
        ]
    );
    assert!(fake.submits.borrow()[0].degraded.is_empty());
    let events = bench.events.borrow();
    assert!(
        events.contains(&Event::Phase {
            name: "lenses".into()
        }),
        "{events:?}"
    );
    assert!(events.contains(&Event::TaskStarted {
        id: "a".into(),
        label: "a".into(),
        agent: Some("rust-reviewer".into()),
        model: Some("big".into()),
        tier: "opus".into()
    }));
    assert!(
        events
            .iter()
            .any(|e| matches!(e, Event::TaskFinished { id, tokens: Some(7), .. } if id == "b")),
        "{events:?}"
    );
    // Each process the round ran is in the run's task ledger with what the host said it spent
    // (realm @nick/craft, node #892).
    let ledger = craft_step::ledger::read(&bench.path("run")).unwrap();
    let mut spent: Vec<(String, Option<u64>, String)> = ledger
        .lines
        .iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => {
                Some((a.id.clone(), a.tokens.map(|t| t.total), a.backend.clone()))
            }
            craft_step::ledger::Line::Launched(_)
            | craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_) => None,
        })
        .collect();
    spent.sort();
    assert_eq!(
        spent,
        [
            ("a".into(), Some(7), "opencode".into()),
            ("b".into(), Some(7), "opencode".into())
        ]
    );
}

#[tokio::test]
async fn a_rust_reviewer_task_without_its_agent_runs_on_review_task_said_degraded() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into()]);
    let fake = bench.fake(vec![Spec("a", "do a", Some("rust-reviewer"))]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(
        argvs(&bench),
        ["run --format json --agent review-task --model big"]
    );
    let messages: Vec<String> = std::fs::read_dir(bench.path(""))
        .unwrap()
        .filter_map(|e| {
            let e = e.unwrap();
            e.file_name()
                .to_string_lossy()
                .starts_with("host.msg-")
                .then(|| std::fs::read_to_string(e.path()).unwrap())
        })
        .collect();
    assert!(
        messages.len() == 1 && messages[0].starts_with("RUBRIC BODY\n\n---\n\n"),
        "{messages:?}"
    );
    let degraded = &fake.submits.borrow()[0].degraded;
    assert_eq!(
        degraded.as_slice(),
        [
            "round 1: 1 task(s) named `rust-reviewer`, an agent this OpenCode does not have or that may not read craft's skills under this run's plugin root, and ran on `review-task` with its prompt body."
        ]
    );
    assert!(bench.events.borrow().contains(&Event::Degraded {
        note: degraded[0].clone()
    }));
}

/// A task whose reads opencode refused, with no answer, could not look: it fails with the host's
/// words and is not handed out again, to meet the same refusal (realm @nick/craft, node #857).
#[tokio::test]
async fn a_task_whose_reads_are_refused_could_not_look_and_is_not_handed_out_again() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into(), "rust-reviewer".into()]);
    let fake = bench.fake(vec![Spec("a", "DENIED", Some("rust-reviewer"))]);
    bench.drive(&fake).await;
    let what = "OpenCode denied external_directory for /run/x";
    assert_eq!(bench.answer("a")["blocked"]["what"], json!(what));
    assert_eq!(bench.calls().len(), 1, "one run, no retry");
    assert_eq!(fake.submits.borrow().len(), 1);
    // The event is the runner's, told before the outcome: the backend's words for the refusal.
    let failure = "gave no answer; the host denied external_directory for /run/x";
    assert!(
        bench.events.borrow().iter().any(
            |e| matches!(e, Event::TaskFailed { id, reason } if id == "a" && reason == failure)
        ),
        "{:?}",
        bench.events.borrow()
    );
}

/// A task whose run looked at the code but had one read outside it refused, and gave no answer, is
/// handed out again as one that gave none is: the refusal did not keep it from looking (realm
/// @nick/craft, node #857).
#[tokio::test]
async fn a_task_with_an_incidental_refusal_and_no_answer_is_handed_out_again() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into(), "rust-reviewer".into()]);
    let fake = bench.fake(vec![Spec("a", "INCIDENTAL", Some("rust-reviewer"))]);
    bench.drive(&fake).await;
    assert_eq!(bench.calls().len(), 3, "asked again each round it was");
    assert!(!bench.path("run/answers/a.json").exists());
    assert!(fake.submits.borrow().iter().all(|s| s.degraded.is_empty()));
}

/// A task that answered though a read was refused keeps its answer, and the submit says it ran
/// weaker than asked — the task and the refusal named — so the report's Degraded section does
/// (realm @nick/craft, node #857).
#[tokio::test]
async fn an_answer_despite_a_refused_read_is_kept_and_said_degraded() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into(), "rust-reviewer".into()]);
    let fake = bench.fake(vec![
        Spec("a", "REFUSED", Some("rust-reviewer")),
        Spec("b", "do b", Some("rust-reviewer")),
    ]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(bench.answer("a"), json!({"answer": "ok"}));
    let note = "OpenCode refused read(/home/u/.cargo/registry/x.rs) to 1 task: a — it answered anyway, and its answer may rest on less than its task asked it to read.";
    let submits = fake.submits.borrow();
    assert_eq!(submits.len(), 1);
    assert_eq!(submits[0].degraded, [note]);
    assert!(
        bench
            .events
            .borrow()
            .contains(&Event::Degraded { note: note.into() })
    );
}

/// The recall of a pinned MCP store runs on `memory-recall`, which reads nothing outside the
/// repository: whatever root the run's craft is read from — Claude Code's plugin cache, say — its
/// message names no file there, so no read of it is refused and the recall is not said degraded
/// (realm @nick/craft, node #951).
#[tokio::test]
async fn a_pinned_recall_on_memory_recall_reads_no_skill_outside_the_repository() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into(), "memory-recall".into()]);
    std::fs::write(
        bench.path("repo/AGENTS.md"),
        "craft-memory: mcp iskron @nick/craft\n",
    )
    .unwrap();
    let fake = bench.fake(vec![Spec("m", "RECALL the project's memory", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    assert_eq!(
        argvs(&bench),
        ["run --format json --agent memory-recall --model big"]
    );
    assert_eq!(bench.answer("m"), json!({"answer": "ok"}));
    let submits = fake.submits.borrow();
    assert!(submits[0].degraded.is_empty(), "{:?}", submits[0].degraded);
    let root = bench.path("root").display().to_string();
    assert!(
        bench.calls().iter().all(|c| !c.contains(&root)),
        "{:?}",
        bench.calls()
    );
}

#[tokio::test]
async fn a_usage_limit_stops_the_round_and_is_an_event() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.concurrency = 1;
    let fake = bench.fake(vec![Spec("a", "LIMIT", None), Spec("b", "do b", None)]);
    bench.drive(&fake).await;
    let limit = fake.submits.borrow()[0].limit.clone();
    assert_eq!(
        limit.as_deref(),
        Some("ERROR: You've hit your usage limit. Try again in 3 hours.")
    );
    assert!(bench.events.borrow().contains(&Event::UsageLimit {
        text: limit.unwrap_or_default()
    }));
}

#[tokio::test]
async fn a_sustained_rate_limit_refusal_stops_the_round_by_its_event_and_is_an_event() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.concurrency = 1;
    let fake = bench.fake(vec![Spec("a", "MAX-RATE", None), Spec("b", "do b", None)]);
    bench.drive(&fake).await;
    // The event's message, not the event: the cause reads as one line wherever it is printed.
    let line = "Claude Max rate limit reached. Wait a moment and try again.";
    let limit = fake.submits.borrow()[0].limit.clone();
    assert_eq!(limit.as_deref(), Some(line));
    assert!(bench.events.borrow().contains(&Event::UsageLimit {
        text: line.to_owned()
    }));
    assert_eq!(
        bench.calls().iter().filter(|c| c.contains("do b")).count(),
        0
    );
}

#[tokio::test]
async fn a_worktree_where_opencode_cannot_be_checked_runs_no_task_and_says_why() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into()]);
    let worktree = bench.path("worktree");
    std::fs::create_dir_all(&worktree).unwrap();
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.worktree = Some(worktree.clone());
    let answer = bench.drive(&fake).await;
    assert!(!answer.finished, "{}", answer.text);
    assert!(
        answer.text.contains("review cannot run its tasks")
            && answer.text.contains(&worktree.display().to_string())
            && answer.text.contains("install.sh --global"),
        "{}",
        answer.text
    );
    assert!(
        !argvs(&bench).iter().any(|a| a.starts_with("run ")),
        "{:?}",
        argvs(&bench)
    );
    assert!(fake.submits.borrow().is_empty(), "nothing is submitted");
    assert_eq!(
        *fake.filed.borrow(),
        ["the craft binary did not finish the run | stopped: the host could not run the tasks"]
    );
}

#[cfg(unix)]
#[tokio::test]
async fn a_step_naming_the_checkout_by_a_symlink_runs_there_as_it_is() {
    let mut bench = Bench::new(HostKind::OpenCode);
    bench.agents = Some(vec!["review-task".into()]);
    let link = bench.path("link");
    std::os::unix::fs::symlink(bench.path("repo"), &link).unwrap();
    let mut fake = bench.fake(vec![Spec("a", "do a", None)]);
    fake.worktree = Some(link);
    let answer = bench.drive(&fake).await;
    assert!(
        answer.finished,
        "no worktree, no preflight: {}",
        answer.text
    );
    assert_eq!(bench.answer("a"), json!({"answer": "ok"}));
}

#[path = "said_drive_tests.rs"]
mod said;

/// Each attempt in the run's task ledger names the model the drive asked its host for and the tier
/// the binary asked for, a task asked again as much as one answered first (realm @nick/craft, node
/// #892).
#[tokio::test]
async fn each_attempt_names_the_model_asked_for_and_its_tier() {
    let bench = Bench::new(HostKind::OpenCode);
    let fake = bench.fake(vec![Spec("a", "FAIL-ONCE", None), Spec("b", "do b", None)]);
    let answer = bench.drive(&fake).await;
    assert!(answer.finished, "{}", answer.text);
    let ledger = craft_step::ledger::read(&bench.path("run")).unwrap();
    let mut asked: Vec<(String, Option<String>, String, String)> = ledger
        .lines
        .into_iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => Some((a.id, a.model, a.tier, a.got)),
            craft_step::ledger::Line::Launched(_)
            | craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_) => None,
        })
        .collect();
    asked.sort();
    let big = || Some("big".to_owned());
    assert_eq!(
        asked,
        [
            ("a".into(), big(), "opus".into(), "answered".into()),
            ("a".into(), big(), "opus".into(), "unanswered".into()),
            ("b".into(), big(), "opus".into(), "answered".into()),
        ]
    );
}
