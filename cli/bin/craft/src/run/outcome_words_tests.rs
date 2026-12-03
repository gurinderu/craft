//! What a task that gave no answer last said, for the run's summary (realm @nick/craft, node
//! #858).

use super::super::HostKind;
use super::{AgentError, Outcome, quit_or, wrote};

/// What `outcome_of` says a task that gave no answer last said, for the run's summary.
fn said(kind: HostKind, e: AgentError) -> Option<String> {
    let o = quit_or(kind, e);
    let Outcome::Unanswered { said, .. } = o else {
        panic!("{o:?}")
    };
    said
}

/// An opencode task that gave no answer said its last words in its reply text, which
/// `opencode run` prints on stdout while its stderr stays empty — as the dimension rust-contracts
/// of a consumer's audit did, three times; another host's stdout is its own stream, so stderr
/// stays its words (realm @nick/craft, node #858).
#[test]
fn an_opencode_task_with_no_answer_said_its_reply_text() {
    let reply = "I ran nothing, reviewed no code and changed no files.\n\n1. allow external-directory reads for the task files, or\n2. paste both files here, or copy them into `/tmp/craft-audit-lm`.\n\nThen I'll carry out the brief as written and end with the `craft-answer` block.";
    let no_answer = |stderr: &str| AgentError::NoAnswer {
        stderr: stderr.into(),
        stdout: reply.into(),
    };
    assert_eq!(
        said(HostKind::OpenCode, no_answer("")).as_deref(),
        Some("Then I'll carry out the brief as written and end with the `craft-answer` block.")
    );
    assert_eq!(
        said(HostKind::OpenCode, no_answer("loading plugins")).as_deref(),
        Some("Then I'll carry out the brief as written and end with the `craft-answer` block."),
        "the agent's own words, not opencode's log"
    );
    assert_eq!(
        said(
            HostKind::OpenCode,
            AgentError::NoAnswer {
                stderr: "overloaded".into(),
                stdout: String::new(),
            }
        )
        .as_deref(),
        Some("overloaded")
    );
    let pi_events = "{\"type\":\"agent_end\"}";
    for kind in [HostKind::Pi, HostKind::Codex] {
        let e = |stderr: &str| AgentError::NoAnswer {
            stderr: stderr.into(),
            stdout: pi_events.into(),
        };
        assert_eq!(said(kind, e("")), None, "{kind:?}");
        assert_eq!(said(kind, e("boom")).as_deref(), Some("boom"), "{kind:?}");
    }
    // What the binary is told of the death stays the agent's stderr alone (#666).
    assert_eq!(wrote(no_answer("")), None);
}

/// A reply that ends on a closing fence, a rule or a bracket said its last words on the line
/// before; one whose every line says nothing leaves opencode's stderr as what it said; a control
/// character never reaches the summary.
#[test]
fn a_reply_ending_on_a_fence_said_its_last_words_before_it() {
    let no_answer = |stderr: &str, stdout: &str| AgentError::NoAnswer {
        stderr: stderr.into(),
        stdout: stdout.into(),
    };
    let fenced = "Then I stop: the task files are outside my reach.\n```json\n```\n---\n}\n";
    assert_eq!(
        said(HostKind::OpenCode, no_answer("", fenced)).as_deref(),
        Some("Then I stop: the task files are outside my reach.")
    );
    assert_eq!(
        said(
            HostKind::OpenCode,
            no_answer("opencode log", "```json\n---\n")
        )
        .as_deref(),
        Some("opencode log")
    );
    assert_eq!(
        said(
            HostKind::OpenCode,
            no_answer("", "done \u{1b}]0;x\u{7}here")
        )
        .as_deref(),
        Some("done ]0;xhere")
    );
}
