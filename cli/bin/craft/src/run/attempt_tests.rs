use std::path::PathBuf;

use craft_agent::{AgentError, AgentReply, Identity, Spent, Usage};
use craft_step::ledger::{Attempt, Line, Tokens};

use super::{Host, Outcome, Said, Task, attempt, refused};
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
        identity: crate::run::identity::Identity::default(),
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
        (&pi, Some("p/m")),
        &Said::of(&Ok(said)),
        &Outcome::Answered,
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
        (&codex, None),
        &Said::of(&Ok(silent)),
        &Outcome::Answered,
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
    let a = of(attempt(&task(), (&pi, None), &Said::default(), &failed));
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
    let a = of(attempt(&task(), (&pi, None), &Said::of(&none), &unanswered));
    assert_eq!(
        (a.tokens.map(|t| t.total), a.cost_usd, a.got.as_str()),
        (Some(10), Some(0.5), "unanswered")
    );
    let failed = Err(AgentError::Failed {
        subtype: "x".into(),
    });
    let a = of(attempt(
        &task(),
        (&pi, None),
        &Said::of(&failed),
        &unanswered,
    ));
    assert_eq!((a.tokens, a.cost_usd), (None, None));
}

#[test]
fn a_task_never_started_ran_no_process_and_a_delegated_one_is_named_apart() {
    let pi = host(HostKind::Pi);
    assert_eq!(
        attempt(&task(), (&pi, None), &Said::default(), &Outcome::NotStarted),
        None
    );
    let mut delegated = host(HostKind::OpenCode);
    delegated.delegate = Some(Delegate::new(|_| true, |_| {}));
    let a = of(attempt(
        &task(),
        (&delegated, None),
        &Said::default(),
        &Outcome::Abandoned,
    ));
    assert_eq!(
        (a.backend.as_str(), a.got.as_str()),
        ("opencode-delegated", "abandoned")
    );
    let own = host(HostKind::OpenCode);
    let a = of(attempt(
        &task(),
        (&own, None),
        &Said::default(),
        &Outcome::Abandoned,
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
    let Line::Attempt(a) = refused(&task(), (&pi, Some("p/m")), spent) else {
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
    let a = of(attempt(&task(), (&pi, None), &Said::of(&denied), &blocked));
    assert_eq!(
        (a.tokens.map(|t| t.total), a.cost_usd),
        (Some(10), Some(0.5))
    );
    let a = of(attempt(&task(), (&pi, None), &Said::from(spent), &blocked));
    assert_eq!(a.cost_usd, Some(0.5));
    // A failed exit or an error event — every opencode rate refusal's form — keeps its spend too.
    let quit = Err(AgentError::Quit {
        code: Some(0),
        stderr: String::new(),
        stdout: "Rate limit exceeded".into(),
        errors: vec!["Rate limit exceeded".into()],
        spent: Box::new(spent),
    });
    let limit = Outcome::Limit("x".into());
    let a = of(attempt(&task(), (&pi, None), &Said::of(&quit), &limit));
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
        (&pi, None),
        &Said::of(&Ok(reply(Some(usage), Some(0.25)))),
        &Outcome::Answered,
    ));
    assert_eq!(a.tokens, None, "never a clamped total");
    assert_eq!(a.cost_usd, Some(0.25));
}

#[test]
fn a_line_names_the_host_s_version_and_its_default_only_when_the_request_named_no_model() {
    let mut oc = host(HostKind::OpenCode);
    oc.identity = crate::run::identity::Identity {
        version: Some("opencode v2.5.1".into()),
        default_model: Some("p/m".into()),
    };
    let said = Said::of(&Ok(reply(None, None)));
    let by_default = of(attempt(&task(), (&oc, None), &said, &Outcome::Answered));
    assert_eq!(
        (
            by_default.host_version.as_deref(),
            by_default.default_model.as_deref()
        ),
        (Some("opencode v2.5.1"), Some("p/m"))
    );
    let named = of(attempt(
        &task(),
        (&oc, Some("q/n")),
        &said,
        &Outcome::Answered,
    ));
    assert_eq!(
        (
            named.host_version.as_deref(),
            named.default_model.as_deref()
        ),
        (Some("opencode v2.5.1"), None)
    );
}
