//! What a pi run's own output comes to, from the process to the probe's verdict and the task's
//! outcome (realm @nick/craft, node #1012): the real backend over a stand-in `pi`.

use std::path::PathBuf;

use craft_agent::pi::Pi;
use craft_agent::{AgentBackend, AgentRequest};
use serde_json::json;

use super::tests::host;
use super::*;
use crate::run::exe::write_executable;
use crate::run::outcome::{Outcome, plan_outcome, stops};
use crate::run::provider::BALANCE;
use crate::run::task::Task;

const LOGIN: &str = "No API key found for openai";
const USAGE: &str = "You've hit your usage limit";
const NO_FUNDS: &str = "402: Insufficient Balance";

fn message(reason: &str, text: &str, error: &str) -> String {
    json!({"type":"message_end","message":{
        "role":"assistant", "stopReason":reason, "errorMessage":error,
        "content":[{"type":"text","text":text}]
    }})
    .to_string()
}

fn prose(text: &str) -> String {
    message("stop", text, "")
}

/// The probe's verdict and the task's outcome on one run of `pi`.
async fn read(stdout: &str, stderr: &str, code: i32) -> (Judged, Outcome) {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("out"), stdout).unwrap();
    std::fs::write(tmp.path().join("err"), stderr).unwrap();
    let command = tmp.path().join("pi");
    let script = format!("#!/bin/sh\ncat out; cat err >&2; exit {code}\n");
    write_executable(&command, &script).unwrap();
    let request = AgentRequest {
        label: "t".into(),
        agent: None,
        prompt: "p".into(),
        model: None,
        thinking: None,
        schema: None,
        allowed_tools: Vec::new(),
        cwd: tmp.path().to_path_buf(),
        needs_skills: true,
        extra_read_files: Vec::new(),
        extra_read_dirs: Vec::new(),
    };
    let pi = Pi {
        command,
        ..Pi::default()
    };
    let result = pi.run(&request).await;
    let task = Task {
        id: "t".into(),
        label: "t".into(),
        model: "opus".into(),
        prompt_file: PathBuf::from("/p"),
        schema_file: PathBuf::from("/s"),
        answer_file: tmp.path().join("answer.json"),
        agent_type: None,
        consumer_agent: None,
        kind: None,
        needs_skills: None,
    };
    let host = host(HostKind::Pi);
    let stopped = result.as_ref().is_err_and(|e| stops(&host, e));
    let judged = judged(&host, &result, &[]);
    let outcome = plan_outcome(&task, result, &host).outcome;
    let stop = matches!(outcome, Outcome::Limit(_) | Outcome::Login(_));
    assert_eq!(stopped, stop, "{outcome:?}");
    (judged, outcome)
}

fn unchecked((judged, outcome): &(Judged, Outcome)) -> bool {
    matches!(judged, Judged::Noted(_)) && matches!(outcome, Outcome::Unanswered { .. })
}

fn login((judged, outcome): &(Judged, Outcome)) -> bool {
    matches!(judged, Judged::Refused(w) if w.contains("not logged in"))
        && matches!(outcome, Outcome::Login(_))
}

fn limit((judged, outcome): &(Judged, Outcome)) -> bool {
    matches!(judged, Judged::Limit(w) if w.contains(USAGE))
        && matches!(outcome, Outcome::Limit(w) if w.contains(USAGE))
}

fn balance((judged, outcome): &(Judged, Outcome)) -> bool {
    matches!(judged, Judged::Limit(w) if w.starts_with(BALANCE))
        && matches!(outcome, Outcome::Limit(w) if w.starts_with(BALANCE))
}

#[tokio::test]
async fn the_model_s_words_on_a_failed_exit_are_never_the_host_s() {
    for words in [LOGIN, USAGE, NO_FUNDS] {
        for stderr in ["", "connection lost"] {
            let got = read(&prose(words), stderr, 1).await;
            assert!(unchecked(&got), "{words} | {stderr}: {got:?}");
        }
    }
}

#[tokio::test]
async fn the_host_s_own_words_on_a_failed_exit_still_stop() {
    type Stops = fn(&(Judged, Outcome)) -> bool;
    let cases: [(&str, Stops); 3] = [(LOGIN, login), (USAGE, limit), (NO_FUNDS, balance)];
    for (words, stop) in cases {
        for (out, err) in [
            (message("error", "", words), ""),
            (words.to_owned(), ""),
            (String::new(), words),
            (prose("fine"), words),
        ] {
            let got = read(&out, err, 1).await;
            assert!(stop(&got), "{out} | {err}: {got:?}");
        }
    }
}

#[tokio::test]
async fn a_refusal_on_stderr_is_read_before_a_reply_with_no_answer_passes() {
    let page = "<html>denied</html>";
    for out in ["OK", "connection lost"] {
        let got = read(out, &format!("{page}\n{NO_FUNDS}"), 0).await;
        assert!(balance(&got), "{out}: {got:?}");
        // The usage limit is read before the balance, a login too.
        let got = read(out, &format!("{NO_FUNDS}\n{USAGE}"), 0).await;
        assert!(limit(&got), "{out}: {got:?}");
        let got = read(out, LOGIN, 0).await;
        assert!(login(&got), "{out}: {got:?}");
        let got = read(out, "403 Forbidden", 0).await.0;
        assert_eq!(got, Judged::Refused("403 Forbidden".into()), "{out}");
        let got = read(out, "429 Too Many Requests", 0).await.0;
        assert!(matches!(got, Judged::Said(_)), "{out}: {got:?}");
    }
    for stderr in ["", page, "<html>402: Insufficient Balance</html>", "a log"] {
        for out in ["OK".to_owned(), prose("OK"), prose(NO_FUNDS)] {
            let (judged, outcome) = read(&out, stderr, 0).await;
            assert_eq!(judged, Judged::Fine, "{out} | {stderr}");
            assert!(matches!(outcome, Outcome::Unanswered { .. }), "{outcome:?}");
        }
    }
}

/// pi's stderr holds only pi's own words, so a refusal there outweighs the model's reply; the
/// reply's own words are read for none.
#[tokio::test]
async fn beside_an_assistant_reply_only_stderr_refuses() {
    let got = read(&prose("OK"), NO_FUNDS, 0).await;
    assert!(balance(&got), "{got:?}");
    for words in [LOGIN, USAGE] {
        let (judged, outcome) = read(&prose(words), "", 0).await;
        assert_eq!(judged, Judged::Fine, "{words}");
        assert!(matches!(outcome, Outcome::Unanswered { .. }), "{outcome:?}");
    }
}

#[tokio::test]
async fn a_balance_refusal_after_a_page_with_a_json_line_stops() {
    let page = "<html><script>\n{\"challenge\":true}\n</script></html>";
    let got = read(&format!("{page}\n{NO_FUNDS}"), "", 1).await;
    assert!(balance(&got), "{got:?}");
    let got = read(page, "", 1).await;
    assert!(unchecked(&got), "{got:?}");
}

/// The status on a page's own line is the page's, and a comment that opens a page is part of it.
#[tokio::test]
async fn a_page_opened_by_a_comment_refuses_nothing() {
    for page in [
        "403 Forbidden: <!-- x --><!DOCTYPE html><html>x</html>".to_owned(),
        "402 Payment Required: <!-- x --><!DOCTYPE html><html>x</html>".to_owned(),
        "402 Payment Required: <!--\n  x\n-->\n<!DOCTYPE html><html>x</html>".to_owned(),
        "402 Payment Required <!-- x --><!doctypehtml><body>x</body>".to_owned(),
        "402\n<!-- notice -->\n<!DOCTYPE html>\n<html>x</html>".to_owned(),
        format!("503 <html>x</html>\n<!--\n{USAGE}\n-->\n<!DOCTYPE html>\n<html>x</html>"),
    ] {
        for (out, err) in [(message("error", "", &page), ""), (String::new(), &page)] {
            let got = read(&out, err, 1).await;
            assert!(unchecked(&got), "{page} | {err}: {got:?}");
        }
    }
}

#[tokio::test]
async fn an_unexplained_error_is_noted_with_what_stderr_says() {
    for out in [String::new(), message("error", "", "")] {
        let got = read(&out, "connection lost", 1).await;
        assert!(unchecked(&got), "{got:?}");
        assert!(
            format!("{:?}", got.0).contains("connection lost"),
            "{got:?}"
        );
    }
}

#[tokio::test]
async fn pi_s_events_alone_leave_the_model_unchecked() {
    let got = read(r#"{"type":"agent_start"}"#, "", 0).await;
    assert!(unchecked(&got), "{got:?}");
}
