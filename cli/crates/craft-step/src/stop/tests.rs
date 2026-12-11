//! The stop's text, its note and resume line, and the tasks it holds.

use super::{Cause, Driven, Stop, deaths, hold, limit, resume, resume_of};
use crate::task::{Counted, TaskState};
use crate::test_kind::task;

#[test]
fn the_limit_text_is_folded_to_one_line_and_cut() {
    let s = limit(&format!("  Claude\n Max\tlimit {}", "x".repeat(300)));
    assert_eq!(s.cause, Cause::Limit);
    assert!(s.text.starts_with("Claude Max limit x"), "{}", s.text);
    assert_eq!(s.text.chars().count(), super::TEXT_MAX);
}

#[test]
fn each_stop_says_its_note_and_when_it_goes_on() {
    let l = limit("rate limit");
    assert_eq!(l.note(), "stopped: usage limit reached (rate limit)");
    assert_eq!(l.when(), "once the limit resets");
    let d = deaths("every agent died".into());
    assert_eq!(
        d.note(),
        "stopped: every agent died, most likely the account's usage limit or an outage"
    );
    assert_eq!(d.when(), "once agents answer again");
    let told = Stop { told: true, ..d };
    assert_eq!(told.note(), "stopped: every agent died");
}

/// The pace's give-up on the request rate is no usage limit: its stop names itself and goes on
/// once the provider takes requests again (realm @nick/craft, node #889).
#[test]
fn a_stop_on_the_request_rate_names_itself_and_when_it_goes_on() {
    let r = limit("the provider kept refusing for its request rate: 429 Too Many Requests");
    assert_eq!(r.cause, Cause::Limit);
    assert_eq!(
        r.note(),
        "stopped: the provider kept refusing for its request rate: 429 Too Many Requests"
    );
    assert_eq!(r.when(), "once the provider takes requests again");
}

#[test]
fn the_resume_line_names_its_kind_and_quotes_the_directory() {
    let line = resume("triage", std::path::Path::new("/r/it's"));
    assert_eq!(line, r"craft triage submit --run '/r/it'\''s' --resume");
}

/// A run the binary drives itself is resumed by its own command with the flags it was given, each
/// value one word for sh; any other by the step protocol's (realm @nick/craft, nodes #855, #856).
#[test]
fn a_driven_run_is_resumed_by_its_own_command() {
    let dir = std::path::Path::new("/r/it's");
    let driven = Driven {
        backend: "opencode".into(),
        flags: vec![
            ("--craft-root".into(), "/p/it's".into()),
            ("--models".into(), "a/b c".into()),
        ],
        switches: Vec::new(),
    };
    assert_eq!(
        resume_of("audit", dir, Some(&driven)),
        r"craft audit run --backend opencode --run '/r/it'\''s' --craft-root '/p/it'\''s' --models 'a/b c'"
    );
    let bare = Driven {
        backend: "codex".into(),
        flags: Vec::new(),
        switches: Vec::new(),
    };
    assert_eq!(
        resume_of("review", dir, Some(&bare)),
        r"craft review run --backend codex --run '/r/it'\''s'"
    );
    assert_eq!(resume_of("audit", dir, None), resume("audit", dir));
    assert_eq!(
        serde_json::to_value(&bare).unwrap(),
        serde_json::json!({"backend": "codex"})
    );
    // A switch is given bare, after the valued flags; a valued flag given empty stays quoted
    // (realm @nick/craft, node #923).
    let switch = Driven {
        backend: "pi".into(),
        flags: vec![("--models".into(), String::new())],
        switches: vec!["--no-preflight".into()],
    };
    assert_eq!(
        resume_of("triage", dir, Some(&switch)),
        r"craft triage run --backend pi --run '/r/it'\''s' --models '' --no-preflight"
    );
    // A state an older binary wrote reads with no switch, and one naming a switch is read by a
    // binary that knows none as its flags alone.
    let old: Driven =
        serde_json::from_value(serde_json::json!({"backend": "pi", "flags": [["--models", ""]]}))
            .unwrap();
    assert!(old.switches.is_empty());
    assert_eq!(
        serde_json::to_value(&switch).unwrap(),
        serde_json::json!({"backend": "pi", "flags": [["--models", ""]], "switches": ["--no-preflight"]})
    );
}

/// A backend or flag name read back from a state edited by hand is printed as one quoted word, so
/// the line runs craft alone; a plain one is printed as it is.
#[test]
fn a_backend_or_flag_holding_more_than_a_word_is_quoted() {
    let odd = Driven {
        backend: "x; sh".into(),
        flags: vec![
            ("--a$(b)".into(), "v".into()),
            ("--concurrency".into(), "2".into()),
        ],
        switches: Vec::new(),
    };
    assert_eq!(
        odd.command("triage", std::path::Path::new("/r")),
        r"craft triage run --backend 'x; sh' --run '/r' '--a$(b)' 'v' --concurrency '2'"
    );
}

#[test]
fn held_tasks_go_pending_again_and_answered_or_abandoned_ones_stay() {
    let mut failed = task();
    failed.state = TaskState::Failed;
    failed.retries = 2;
    failed.error = Some("e".into());
    failed.refused = Some(serde_json::json!({}));
    failed.counted = Some(Counted {
        print: "p".into(),
        at: 0,
        again: false,
    });
    let mut answered = task();
    answered.state = TaskState::Answered;
    let mut gone = task();
    gone.state = TaskState::Failed;
    gone.abandoned = true;
    let mut tasks = [failed, answered, gone];
    hold(&mut tasks);
    let [f, a, g] = &tasks;
    assert_eq!((f.state, f.retries), (TaskState::Pending, 0));
    assert!(f.error.is_none() && f.refused.is_none() && f.counted.is_some());
    assert_eq!(a.state, TaskState::Answered);
    assert_eq!(g.state, TaskState::Failed);
}

#[test]
fn hold_pending_clears_the_pending_tasks_ladders_and_leaves_failed_ones_failed() {
    let mut pending = task();
    pending.retries = 2;
    pending.error = Some("e".into());
    pending.refused = Some(serde_json::json!({}));
    let mut failed = task();
    failed.state = TaskState::Failed;
    failed.retries = 3;
    let mut tasks = [pending, failed];
    super::hold_pending(&mut tasks);
    let [p, f] = &tasks;
    assert_eq!((p.state, p.retries), (TaskState::Pending, 0));
    assert!(p.error.is_none() && p.refused.is_none());
    assert_eq!((f.state, f.retries), (TaskState::Failed, 3));
}

/// A host binary named by a path is rooted where the run's tasks start it — the repository on
/// Unix, this directory on Windows — and only it; one named bare, or by an absolute path, stays as
/// it is, so rooting a command twice changes nothing (realm @nick/craft, node #856).
#[test]
fn a_host_bin_path_is_rooted_where_the_tasks_start_it() {
    let repo = std::path::Path::new("/w");
    let driven = |bin: &str| Driven {
        backend: "pi".into(),
        flags: vec![
            ("--models".into(), "a/b".into()),
            (super::HOST_BIN.into(), bin.into()),
        ],
        switches: Vec::new(),
    };
    let rooted = driven("bin/pi").rooted(repo);
    let found = if cfg!(windows) {
        std::path::absolute("bin/pi").unwrap()
    } else {
        repo.join("bin/pi")
    };
    assert_eq!(rooted, driven(&found.display().to_string()));
    assert_eq!(rooted.clone().rooted(std::path::Path::new("/x")), rooted);
    assert_eq!(driven("pi").rooted(repo), driven("pi"));
    let at = std::env::current_dir().unwrap().join("pi");
    let absolute = at.display().to_string();
    assert_eq!(driven(&absolute).rooted(repo), driven(&absolute));
}
