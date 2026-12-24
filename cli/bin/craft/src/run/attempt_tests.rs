use std::path::PathBuf;

use craft_agent::{AgentError, AgentReply, Identity, Spent, Usage};
use craft_step::ledger::{Attempt, Line, Tokens};

use super::{Host, Outcome, Placed, Said, Task, attempt, refused};

/// A request placed on `model` (`None`, the host's) and `agent`, with no body.
fn placed(model: Option<&str>, agent: Option<&str>) -> Placed {
    Placed {
        model: model.map(str::to_owned),
        agent: agent.map(str::to_owned),
        body: String::new(),
        via: None,
    }
}
use crate::run::HostKind;
use crate::run::delegate::Delegate;
use crate::run::models::thinking_table;

fn host(kind: HostKind) -> Host {
    Host {
        kind,
        models: std::iter::empty().collect(),
        thinking: thinking_table("", "--thinking").unwrap(),
        command: PathBuf::from("x"),
        agents: None,
        delegate: None,
        opencode_server: None,
        identity: crate::run::identity::Identity::default(),
        derived_models: Vec::new(),
    }
}

fn task() -> Task {
    Task {
        id: "lens-rust-errors-r1".into(),
        label: "lens:rust:errors r1".into(),
        model: "opus".into(),
        prompt_file: PathBuf::from("/p"),
        schema_file: PathBuf::from("/s"),
        answer_file: PathBuf::from("/a"),
        agent_type: None,
        consumer_agent: None,
        kind: Some("lens".into()),
        needs_skills: None,
    }
}

fn reply(usage: Option<Usage>, cost_usd: Option<f64>) -> AgentReply {
    AgentReply {
        structured: None,
        text: None,
        usage,
        cost_usd,
        denials: Vec::new(),
        identity: Some(Identity {
            agent: None,
            models: vec!["p/m".into()],
            source: "pi.message_end".into(),
        }),
    }
}

fn of(line: Option<Line>) -> Attempt {
    let Some(Line::Attempt(a)) = line else {
        panic!("not an attempt: {line:?}");
    };
    a
}

#[test]
fn a_spend_the_host_said_is_kept_whole_and_one_it_did_not_say_is_unknown() {
    let pi = host(HostKind::Pi);
    let usage = Usage {
        input: 3,
        output: 2,
        cache_read: 10,
        cache_write: 1,
    };
    let said = reply(Some(usage), Some(0.25));
    let a = of(attempt(
        &task(),
        (&pi, &placed(Some("p/m"), None)),
        &Said::of(&Ok(said)),
        &Outcome::Answered,
        None,
    ));
    assert_eq!(
        (a.backend.as_str(), a.tier.as_str(), a.model.as_deref()),
        ("pi", "opus", Some("p/m"))
    );
    assert_eq!(a.models, ["p/m"]);
    assert_eq!(
        a.tokens,
        Some(Tokens {
            input: 3,
            output: 2,
            cache_read: 10,
            cache_write: 1,
            total: 16
        })
    );
    assert_eq!((a.cost_usd, a.got.as_str()), (Some(0.25), "answered"));

    let codex = host(HostKind::Codex);
    let silent = reply(None, None);
    let a = of(attempt(
        &task(),
        (&codex, &Placed::default()),
        &Said::of(&Ok(silent)),
        &Outcome::Answered,
        None,
    ));
    assert_eq!(
        (a.backend.as_str(), a.tokens, a.cost_usd),
        ("codex", None, None)
    );
    let failed = Outcome::Unanswered {
        why: "x".into(),
        said: None,
        wrote: None,
    };
    let a = of(attempt(
        &task(),
        (&pi, &Placed::default()),
        &Said::default(),
        &failed,
        None,
    ));
    assert_eq!((a.tokens, a.got.as_str()), (None, "unanswered"));
}

/// A process that gave no answer still spent what its host said: it is kept on its attempt; any
/// other failure said no spend this driver reads.
#[test]
fn a_spend_said_beside_no_answer_is_kept_and_another_failure_says_none() {
    let pi = host(HostKind::Pi);
    let usage = Usage {
        input: 1,
        output: 2,
        cache_read: 3,
        cache_write: 4,
    };
    let unanswered = Outcome::Unanswered {
        why: "x".into(),
        said: None,
        wrote: None,
    };
    let none = Err(AgentError::NoAnswer {
        stderr: String::new(),
        stdout: "no answer block".into(),
        spent: Spent {
            usage: Some(usage),
            cost_usd: Some(0.5),
        },
    });
    let a = of(attempt(
        &task(),
        (&pi, &Placed::default()),
        &Said::of(&none),
        &unanswered,
        None,
    ));
    assert_eq!(
        (a.tokens.map(|t| t.total), a.cost_usd, a.got.as_str()),
        (Some(10), Some(0.5), "unanswered")
    );
    let failed = Err(AgentError::Failed {
        subtype: "x".into(),
    });
    let a = of(attempt(
        &task(),
        (&pi, &Placed::default()),
        &Said::of(&failed),
        &unanswered,
        None,
    ));
    assert_eq!((a.tokens, a.cost_usd), (None, None));
}

#[test]
fn a_task_never_started_ran_no_process_and_a_delegated_one_is_named_apart() {
    let pi = host(HostKind::Pi);
    assert_eq!(
        attempt(
            &task(),
            (&pi, &Placed::default()),
            &Said::default(),
            &Outcome::NotStarted,
            None,
        ),
        None
    );
    let mut delegated = host(HostKind::OpenCode);
    delegated.delegate = Some(Delegate::new(|_| true, |_| {}));
    let a = of(attempt(
        &task(),
        (&delegated, &Placed::default()),
        &Said::default(),
        &Outcome::Abandoned,
        None,
    ));
    assert_eq!(
        (a.backend.as_str(), a.got.as_str()),
        ("opencode-delegated", "abandoned")
    );
    let own = host(HostKind::OpenCode);
    let a = of(attempt(
        &task(),
        (&own, &Placed::default()),
        &Said::default(),
        &Outcome::Abandoned,
        None,
    ));
    assert_eq!(a.backend, "opencode");
}

/// A process refused for its request rate and asked again is its own attempt, `refused`, with
/// what its host said it spent; a denial with no answer keeps its spend too.
#[test]
fn a_refused_process_is_its_own_attempt_and_a_denial_keeps_its_spend() {
    let pi = host(HostKind::Pi);
    let spent = Spent {
        usage: Some(Usage {
            input: 1,
            output: 2,
            cache_read: 3,
            cache_write: 4,
        }),
        cost_usd: Some(0.5),
    };
    let Line::Attempt(a) = refused(&task(), (&pi, &placed(Some("p/m"), None)), spent, None) else {
        panic!("not an attempt");
    };
    assert_eq!(
        (
            a.got.as_str(),
            a.model.as_deref(),
            a.tokens.map(|t| t.total),
            a.cost_usd
        ),
        ("refused", Some("p/m"), Some(10), Some(0.5))
    );
    let denied = Err(AgentError::Denied {
        denials: Vec::new(),
        looked: false,
        cwd: PathBuf::from("/"),
        stderr: String::new(),
        stdout: String::new(),
        spent: Box::new(spent),
    });
    let blocked = Outcome::Blocked("x".into());
    let a = of(attempt(
        &task(),
        (&pi, &Placed::default()),
        &Said::of(&denied),
        &blocked,
        None,
    ));
    assert_eq!(
        (a.tokens.map(|t| t.total), a.cost_usd),
        (Some(10), Some(0.5))
    );
    let a = of(attempt(
        &task(),
        (&pi, &Placed::default()),
        &Said::from(spent),
        &blocked,
        None,
    ));
    assert_eq!(a.cost_usd, Some(0.5));
    // A failed exit or an error event — every opencode rate refusal's form — keeps its spend too.
    let quit = Err(AgentError::Quit {
        code: Some(0),
        stderr: String::new(),
        stdout: "Rate limit exceeded".into(),
        errors: vec!["Rate limit exceeded".into()],
        marks: Vec::new(),
        spent: Box::new(spent),
    });
    let limit = Outcome::Limit("x".into());
    let a = of(attempt(
        &task(),
        (&pi, &Placed::default()),
        &Said::of(&quit),
        &limit,
        None,
    ));
    assert_eq!(
        (a.tokens.map(|t| t.total), a.cost_usd, a.got.as_str()),
        (Some(10), Some(0.5), "limit")
    );
}

#[test]
fn counts_whose_total_is_past_a_count_leave_the_attempt_s_tokens_unknown() {
    let pi = host(HostKind::Pi);
    let usage = Usage {
        input: u64::MAX,
        output: 1,
        ..Usage::default()
    };
    let a = of(attempt(
        &task(),
        (&pi, &Placed::default()),
        &Said::of(&Ok(reply(Some(usage), Some(0.25)))),
        &Outcome::Answered,
        None,
    ));
    assert_eq!(a.tokens, None, "never a clamped total");
    assert_eq!(a.cost_usd, Some(0.25));
}

#[test]
fn a_line_names_the_host_s_version_and_the_model_its_agent_runs_on_only_when_the_request_named_none()
 {
    let mut oc = host(HostKind::OpenCode);
    let via = crate::run::identity::Via::tasks(&oc, std::path::Path::new("/root"), "/r".as_ref());
    oc.identity = crate::run::identity::Identity {
        version: Some("opencode v2.5.1".into()),
        default_model: Some("p/a".into()),
        agent_models: Some(
            [
                ("review-task".to_owned(), Some("p/b".to_owned())),
                ("memory-recall".to_owned(), None),
            ]
            .into_iter()
            .collect(),
        ),
        asked: Some(via.clone()),
    };
    let said = Said::of(&Ok(reply(None, None)));
    let run =
        |model: Option<&str>, agent: Option<&str>, how: Option<&crate::run::identity::Via>| {
            let p = Placed {
                via: how.cloned(),
                ..placed(model, agent)
            };
            let a = of(attempt(&task(), (&oc, &p), &said, &Outcome::Answered, None));
            (a.host_version, a.default_model)
        };
    let on = |model: Option<&str>, agent: Option<&str>| run(model, agent, Some(&via));
    let elsewhere = crate::run::identity::Via {
        cwd: "/worktree".into(),
        ..via.clone()
    };
    assert_eq!(
        run(None, Some("review-task"), Some(&elsewhere)),
        (Some("opencode v2.5.1".to_owned()), None),
        "a task run otherwise than the host was asked: its model unknown"
    );
    let v = || Some("opencode v2.5.1".to_owned());
    assert_eq!(
        on(None, Some("review-task")),
        (v(), Some("p/b".into())),
        "the agent's own"
    );
    assert_eq!(
        on(None, Some("memory-recall")),
        (v(), Some("p/a".into())),
        "the configuration's, its agent naming none"
    );
    assert_eq!(
        on(None, Some("unlisted")),
        (v(), None),
        "an agent the list does not name"
    );
    assert_eq!(on(Some("q/n"), Some("review-task")), (v(), None), "named");
}

#[test]
fn a_line_names_the_agent_its_process_ran_on_and_where_its_body_came_from() {
    let oc = host(HostKind::OpenCode);
    let said = Said::of(&Ok(reply(None, None)));
    for (agent, body) in [
        ("rust-reviewer", "own"),
        ("review-task", "claude-code:rust-reviewer"),
        ("review-task", "bare"),
    ] {
        let p = Placed {
            body: body.into(),
            ..placed(None, Some(agent))
        };
        let a = of(attempt(&task(), (&oc, &p), &said, &Outcome::Answered, None));
        assert_eq!(
            (a.agent.as_deref(), a.body.as_deref()),
            (Some(agent), Some(body))
        );
    }
    let a = of(attempt(
        &task(),
        (&oc, &Placed::default()),
        &said,
        &Outcome::Answered,
        None,
    ));
    assert_eq!((a.agent, a.body), (None, None), "none said, none written");
}
