use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::*;

fn task(id: &str) -> Task {
    Task {
        id: id.into(),
        label: id.into(),
        model: "opus".into(),
        prompt_file: PathBuf::from("/p"),
        schema_file: PathBuf::from("/s"),
        answer_file: PathBuf::from("/a"),
        agent_type: None,
        consumer_agent: None,
        kind: None,
        needs_skills: None,
    }
}

#[test]
fn a_round_counts_what_ran_and_says_each_outcome() {
    let tasks: Vec<Task> = ["a", "b", "c", "d", "e"].into_iter().map(task).collect();
    let outcomes: BTreeMap<usize, Outcome> = [
        (0, Outcome::Abandoned),
        (
            1,
            Outcome::Unanswered {
                why: "x".into(),
                said: Some("boom".into()),
                wrote: Some("Insufficient Balance".into()),
            },
        ),
        (2, Outcome::Limit("hit your limit".into())),
        (3, Outcome::NotStarted),
        (4, Outcome::Login("no login".into())),
    ]
    .into_iter()
    .collect();
    let lines = std::cell::RefCell::new(Vec::new());
    let r = gather(&tasks, &outcomes, vec!["note".into()], "OpenCode", &|l| {
        lines.borrow_mut().push(l.to_owned());
    });
    assert_eq!(r.abandoned, ["a"]);
    assert_eq!(r.errors, ["boom"]);
    assert_eq!(r.died, ["b=Insufficient Balance"]);
    assert_eq!(r.limit.as_deref(), Some("hit your limit"));
    assert_eq!(r.login.as_deref(), Some("no login"));
    assert_eq!(r.dispatched, 4);
    assert!(r.all_died);
    assert_eq!(r.degraded, ["note"]);
    assert!(
        lines
            .borrow()
            .iter()
            .any(|l| l.starts_with("⛔ usage limit reached"))
    );
}

#[test]
fn one_answer_keeps_the_round_alive() {
    let tasks = vec![task("a"), task("b")];
    let outcomes: BTreeMap<usize, Outcome> = [(0, Outcome::Answered), (1, Outcome::Abandoned)]
        .into_iter()
        .collect();
    assert!(!gather(&tasks, &outcomes, Vec::new(), "OpenCode", &|_| {}).all_died);
}

fn refused(targets: &[&str]) -> Outcome {
    Outcome::AnsweredRefused(targets.iter().map(|&t| t.to_owned()).collect())
}

/// Answers given despite refused tool uses keep the round alive and are said among its degraded
/// notes, after the round's own: one note per refused tool use, every task it was refused to named
/// on it, not one per task (realm @nick/craft, node #857).
#[test]
fn answers_despite_refusals_are_answers_and_one_degraded_note_per_refusal() {
    let tasks = vec![task("a"), task("b"), task("c"), task("d")];
    let outcomes: BTreeMap<usize, Outcome> = [
        (0, refused(&["read(/reg/x.rs)", "read(/reg/y.rs)"])),
        (1, Outcome::Abandoned),
        (2, refused(&["read(/reg/x.rs)"])),
        (3, refused(&["read(/reg/x.rs)"])),
    ]
    .into_iter()
    .collect();
    let r = gather(&tasks, &outcomes, vec!["note".into()], "OpenCode", &|_| {});
    assert!(!r.all_died);
    assert_eq!(
        r.degraded,
        [
            "note",
            "OpenCode refused read(/reg/x.rs) to 3 tasks: a, c, d — they answered anyway, and their answers may rest on less than their tasks asked them to read.",
            "OpenCode refused read(/reg/y.rs) to 1 task: a — it answered anyway, and its answer may rest on less than its task asked it to read.",
        ]
    );
    assert_eq!(r.dispatched, 4);
}

/// Past ten refused tool uses, the rest are one note that names every task they were refused to.
#[test]
fn refused_tool_uses_past_ten_are_one_note() {
    let tasks = vec![task("a"), task("b")];
    let many: Vec<String> = (0..12).map(|i| format!("read(/r/{i})")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let outcomes: BTreeMap<usize, Outcome> = [(0, refused(&many)), (1, refused(&["read(/r/11)"]))]
        .into_iter()
        .collect();
    let r = gather(&tasks, &outcomes, Vec::new(), "OpenCode", &|_| {});
    assert_eq!(r.degraded.len(), 11, "{:?}", r.degraded);
    assert!(r.degraded[9].starts_with("OpenCode refused read(/r/9) to 1 task: a"));
    assert_eq!(
        r.degraded[10],
        "OpenCode refused 2 more tool uses to tasks that answered anyway: a, b."
    );
}

/// A task that answered it could not look gave an answer: its reason is said apart from what the
/// tasks with no answer last wrote, as the dimension rust-security of a consumer's audit answered
/// beside rust-contracts, which gave none (realm @nick/craft, node #858).
#[test]
fn a_task_that_could_not_look_is_not_one_that_gave_no_answer() {
    let tasks = vec![task("security"), task("contracts")];
    let why = "none of this dimension's tools ran: cargo-audit not installed";
    let outcomes: BTreeMap<usize, Outcome> = [
        (0, Outcome::Blocked(why.into())),
        (
            1,
            Outcome::Unanswered {
                why: "OpenCode gave no answer: …".into(),
                said: Some("Then I'll carry out the brief as written.".into()),
                wrote: None,
            },
        ),
    ]
    .into_iter()
    .collect();
    let r = gather(&tasks, &outcomes, Vec::new(), "OpenCode", &|_| {});
    assert_eq!(r.errors, ["Then I'll carry out the brief as written."]);
    assert_eq!(r.blocked, [why]);
}

/// A task whose agent wrote nothing tells the binary nothing, so the stop keeps its guess rather
/// than naming craft's own words (realm @nick/craft, node #666).
#[test]
fn a_task_whose_agent_wrote_nothing_is_not_said_to_have_died_of_anything() {
    let tasks = vec![task("a")];
    let outcomes: BTreeMap<usize, Outcome> = [(
        0,
        Outcome::Unanswered {
            why: "opencode gave no answer: ".into(),
            said: None,
            wrote: None,
        },
    )]
    .into_iter()
    .collect();
    let r = gather(&tasks, &outcomes, Vec::new(), "OpenCode", &|_| {});
    assert!(r.all_died);
    assert!(r.died.is_empty(), "{:?}", r.died);
}

/// Each run asked again for its request rate is recorded as its own `refused` attempt paired with
/// its launch, in the order refused; the one the pace gave up on is kept by the index of the task
/// its request ran for, as the round's own attempts are made, for that task's attempt to carry its
/// spend (realm @nick/craft, nodes #892, #954).
#[test]
fn a_run_asked_again_is_its_own_attempt_and_the_given_up_one_lends_its_spend() {
    let dir = tempfile::tempdir().unwrap();
    let host = Host {
        kind: super::super::HostKind::Pi,
        models: std::iter::empty().collect(),
        thinking: crate::run::models::thinking_table("", "--thinking").unwrap(),
        command: PathBuf::from("x"),
        agents: None,
        delegate: None,
        opencode_server: None,
        identity: crate::run::identity::Identity::default(),
        derived_models: Vec::new(),
    };
    let tasks: Vec<Task> = ["a", "b", "c"].into_iter().map(task).collect();
    let spent = |cost| Spent {
        usage: None,
        cost_usd: Some(cost),
    };
    // Requests 0 and 1 ran for tasks 2 and 0.
    let ran = [2, 0];
    let set_aside = [
        (1, spent(1.0), true),
        (0, spent(2.0), true),
        (1, spent(3.0), false),
    ];
    let asked = [
        crate::run::attempt::Placed {
            model: Some("p/two".to_owned()),
            ..crate::run::attempt::Placed::default()
        },
        crate::run::attempt::Placed::default(),
    ];
    let ledger = RoundLedger::new(dir.path(), host, &tasks, &ran, &asked);
    ledger.record_launch("a");
    ledger.record_launch("c");
    for &(index, sp, again) in &set_aside {
        if again {
            ledger.record_refused(&tasks[ran[index]].id, sp);
        }
    }
    let read = craft_step::ledger::read(dir.path()).unwrap();
    assert!(
        craft_step::ledger::unmatched_launches(&read.lines).is_empty(),
        "every refused attempt matches its launch: {:?}",
        read.lines
    );
    let said: Vec<(String, Option<String>, Option<f64>, String)> = read
        .lines
        .into_iter()
        .filter_map(|l| match l {
            craft_step::ledger::Line::Attempt(a) => Some((a.id, a.model, a.cost_usd, a.got)),
            craft_step::ledger::Line::Launched(_) => None,
            other @ (craft_step::ledger::Line::Settled(_)
            | craft_step::ledger::Line::Verified(_)) => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(
        said,
        [
            ("a".into(), None, Some(1.0), "refused".into()),
            (
                "c".into(),
                Some("p/two".into()),
                Some(2.0),
                "refused".into()
            )
        ]
    );
    assert_eq!(
        gave_up_of(&set_aside, &ran),
        [(0, spent(3.0))].into_iter().collect(),
        "request 1 ran for task 0"
    );
}

/// The run the pace gave up on carries its refusal's spend on its own attempt; any other run what
/// its outcome says, a refusal's spend for another run never taken.
#[test]
fn the_given_up_run_carries_its_refusal_s_spend() {
    let host = Host {
        kind: super::super::HostKind::Pi,
        models: std::iter::empty().collect(),
        thinking: crate::run::models::thinking_table("", "--thinking").unwrap(),
        command: PathBuf::from("x"),
        agents: None,
        delegate: None,
        opencode_server: None,
        identity: crate::run::identity::Identity::default(),
        derived_models: Vec::new(),
    };
    let spent = Spent {
        usage: None,
        cost_usd: Some(0.5),
    };
    let cost = |reply: &Result<AgentReply, AgentError>, gave_up: Option<&Spent>| {
        let said = said_of(reply, gave_up);
        let limit = Outcome::Limit("x".into());
        match crate::run::attempt::attempt(
            &task("a"),
            (&host, &crate::run::attempt::Placed::default()),
            &said,
            &limit,
            None,
        ) {
            Some(craft_step::ledger::Line::Attempt(a)) => a.cost_usd,
            other => panic!("{other:?}"),
        }
    };
    let gave_up = Err(AgentError::RateRefused("429".into()));
    assert_eq!(cost(&gave_up, Some(&spent)), Some(0.5));
    assert_eq!(cost(&gave_up, None), None);
    let failed = Err(AgentError::Failed {
        subtype: "x".into(),
    });
    assert_eq!(cost(&failed, Some(&spent)), None);
}

/// The log names the cause a round stopped for: a refusal for the balance or the rate names
/// itself, the account's usage limit is said so (realm @nick/craft, node #639).
#[test]
fn the_stop_s_log_line_names_its_cause() {
    let balance = format!("{}402: no", super::super::provider::BALANCE);
    let rate = AgentError::RateRefused("429".into()).to_string();
    for (limit, said) in [
        (balance.clone(), balance),
        (rate.clone(), rate),
        (
            "hit your limit".to_owned(),
            "usage limit reached (hit your limit)".to_owned(),
        ),
    ] {
        let tasks = vec![task("a")];
        let outcomes: BTreeMap<usize, Outcome> = [(0, Outcome::Limit(limit))].into_iter().collect();
        let lines = std::cell::RefCell::new(Vec::new());
        gather(&tasks, &outcomes, Vec::new(), "Codex", &|l| {
            lines.borrow_mut().push(l.to_owned());
        });
        let stop = format!(
            "⛔ {said} — no further task is started; the run reports what it has as INCOMPLETE"
        );
        assert!(lines.borrow().contains(&stop), "{:?}", lines.borrow());
    }
}

/// Only a task that gave no answer tells the binary the error its host reported: one that stopped
/// the run or answered tells nothing (realm @nick/craft, node #639).
#[test]
fn only_a_task_left_unanswered_tells_its_host_s_error() {
    let line = || Some("ERROR: unexpected status 401 Unauthorized: Missing bearer".to_owned());
    for stopped in [
        Outcome::Limit("the provider refused for its account's balance or quota: x".into()),
        Outcome::Login("Codex is not logged in".into()),
        Outcome::Gone("gone".into()),
        Outcome::Answered,
        Outcome::Abandoned,
    ] {
        assert_eq!(host_error("a", &stopped, line()), None, "{stopped:?}");
    }
    let unanswered = Outcome::Unanswered {
        why: "x".into(),
        said: None,
        wrote: None,
    };
    assert_eq!(
        host_error("a", &unanswered, line()).as_deref(),
        Some("a=ERROR: unexpected status 401 Unauthorized: Missing bearer")
    );
    assert_eq!(host_error("a", &unanswered, None), None);
}

/// A stop finds one run cut off and another still waiting: only the one it cut off had a process,
/// so only its outcome is a stopped failure the ledger keeps an attempt of (realm @nick/craft,
/// node #892).
#[test]
fn a_stop_fails_the_run_it_cut_off_and_leaves_the_waiting_one_never_started() {
    use craft_agent::runner::Batch;

    let started = BTreeSet::from([0]);
    let replies = stopped_replies(Batch::Stopped(vec![None, None]), &started);
    assert!(
        matches!(&replies[0], Err(AgentError::Failed { subtype }) if subtype == "stopped"),
        "{replies:?}"
    );
    assert!(
        matches!(replies[1], Err(AgentError::NotStarted)),
        "{replies:?}"
    );
    let host = Host {
        kind: super::super::HostKind::Pi,
        models: std::iter::empty().collect(),
        thinking: crate::run::models::thinking_table("", "--thinking").unwrap(),
        command: PathBuf::from("x"),
        agents: None,
        delegate: None,
        opencode_server: None,
        identity: crate::run::identity::Identity::default(),
        derived_models: Vec::new(),
    };
    let [cut, waiting]: [Result<AgentReply, AgentError>; 2] = replies.try_into().unwrap();
    let cut = super::super::outcome::outcome_of(&task("a"), cut, &host);
    assert!(
        crate::run::attempt::attempt(
            &task("a"),
            (&host, &crate::run::attempt::Placed::default()),
            &Said::default(),
            &cut,
            None,
        )
        .is_some()
    );
    let waiting = super::super::outcome::outcome_of(&task("b"), waiting, &host);
    assert!(
        crate::run::attempt::attempt(
            &task("b"),
            (&host, &crate::run::attempt::Placed::default()),
            &Said::default(),
            &waiting,
            None,
        )
        .is_none(),
        "a request a stop found waiting ran no process"
    );
}
